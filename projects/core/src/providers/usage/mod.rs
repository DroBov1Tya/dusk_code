//! The usage windows of a subscription or key, where the provider's own endpoint tells them
//! to a plain API key. Asked when the provider is checked, as its balance is, never more
//! often; what comes back is kept with the account's other limits. A provider without
//! such an endpoint gets nothing here.

mod chutes;
mod kimi;
mod minimax;
mod synthetic;
mod zai;

use std::time::Duration;

use anyhow::{Result, anyhow};
use reqwest::Url;
use serde_json::{Map, Value};

use crate::config::ProviderConfig;

use super::balance::{Ask, ask_json, ask_json_at};
use super::limits::{Account, Polled, WindowAmount, WindowKind, until_unix};
use dusk_protocol::model::UsageUnit;

const TIMEOUT: Duration = Duration::from_secs(10);
/// A provider-given window name is shown, so it is held to plain short words.
const MAX_NAME: usize = 40;

/// The usage endpoints a plain API key may read. All but NanoGPT's are not in their
/// provider's documentation and are known only from other open-source clients, so their
/// readers take nothing on trust: whatever does not parse is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UsageApi {
    /// https://docs.nano-gpt.com/api-reference/endpoint/subscription-usage
    Nanogpt,
    Zai,
    Chutes,
    Synthetic,
    Kimi,
    Minimax,
}

/// Matched by the exact host of the base URL, so the key is sent only to a host of the
/// provider it was made for.
fn api(settings: &ProviderConfig) -> Option<UsageApi> {
    let host = Url::parse(&settings.base_url).ok()?.host_str()?.to_owned();
    match host.as_str() {
        "nano-gpt.com" | "api.nano-gpt.com" => Some(UsageApi::Nanogpt),
        "api.z.ai" | "open.bigmodel.cn" => Some(UsageApi::Zai),
        "llm.chutes.ai" => Some(UsageApi::Chutes),
        "api.synthetic.new" => Some(UsageApi::Synthetic),
        "api.kimi.com" => Some(UsageApi::Kimi),
        "api.minimax.io" | "api.minimaxi.com" => Some(UsageApi::Minimax),
        _ => None,
    }
}

/// Reads the provider's usage windows into its account's limits. A provider without a
/// usage endpoint is not asked. A failed read is logged, never with the key or the
/// answer; it keeps what a documented endpoint said before, and clears what an
/// undocumented one said, since a failure there may mean the endpoint changed.
pub async fn fetch(settings: &ProviderConfig) {
    let Some(api) = api(settings) else { return };
    let error = match tokio::time::timeout(TIMEOUT, read(settings, api)).await {
        Ok(Ok(windows)) => return Account::of(settings).note_polled(windows),
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "no answer in time".to_owned(),
    };
    if api == UsageApi::Nanogpt {
        tracing::warn!("provider usage windows not read: {error}");
    } else {
        tracing::debug!("provider usage windows not read ({api:?}): {error}");
        Account::of(settings).note_polled(Vec::new());
    }
}

async fn read(settings: &ProviderConfig, api: UsageApi) -> Result<Vec<Polled>> {
    let get = |path, ask| async move {
        ask_json(settings, path, ask, "the usage")
            .await
            .map(|(value, _)| value)
    };
    match api {
        UsageApi::Nanogpt => nanogpt(&get("/api/subscription/v1/usage", Ask::Get).await?),
        UsageApi::Zai => zai::parse(&get(zai::PATH, Ask::GetWithPlainKey).await?),
        UsageApi::Synthetic => synthetic::parse(&get(synthetic::PATH, Ask::Get).await?),
        UsageApi::Kimi => kimi::parse(&get(kimi::PATH, Ask::Get).await?),
        UsageApi::Minimax => minimax::parse(&get(minimax::PATH, Ask::Get).await?),
        UsageApi::Chutes => {
            let url = Url::parse(chutes::URL)?;
            chutes::parse(&ask_json_at(settings, url, Ask::Get, "the usage").await?)
        }
    }
}

/// The error of an answer that is not in the shape a reader knows; it says nothing of
/// the answer itself.
fn unknown() -> anyhow::Error {
    anyhow!("the answer has no usage in the expected place")
}

/// A finite number, given as a JSON number or as a numeric string, as the undocumented
/// endpoints write them; anything else is none.
fn number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) if text.len() <= 32 => text.trim().parse().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

/// A whole number that is not negative, as [`number`] reads it.
fn count(value: &Value) -> Option<u64> {
    let number = number(value)?;
    (number >= 0. && number.fract() == 0. && number < u64::MAX as f64).then_some(number as u64)
}

/// The wait until a Unix time written in milliseconds, or in seconds when it is too
/// small to be milliseconds of this century.
fn until_unix_any(value: &Value) -> Option<Duration> {
    let stamp = count(value)?;
    until_unix(if stamp >= 1_000_000_000_000 {
        stamp / 1_000
    } else {
        stamp
    })
}

/// The wait until an RFC 3339 time; zero once it has passed.
fn until_rfc3339(value: &Value) -> Option<Duration> {
    let reset = chrono::DateTime::parse_from_rfc3339(value.as_str()?).ok()?;
    let wait = reset.signed_duration_since(chrono::Utc::now());
    Some(wait.to_std().unwrap_or(Duration::ZERO))
}

/// The usual window of a length in minutes; another length is not named here.
fn kind_of(minutes: u64) -> Option<WindowKind> {
    match minutes {
        300 => Some(WindowKind::FiveHour),
        1_440 => Some(WindowKind::Daily),
        10_080 => Some(WindowKind::Weekly),
        _ => None,
    }
}

/// NanoGPT's subscription: each limit `limits.<name>` that is set has a counter `<name>`
/// with `used`, `percentUsed` (a fraction) and `resetAt` (Unix ms). The name says the
/// window and the unit: `dailyInputTokens`, `weeklyInputTokens`, `dailyImages`. A counter
/// marked `degraded` has no numbers and is left out rather than shown as empty.
fn nanogpt(value: &Value) -> Result<Vec<Polled>> {
    let state = value["state"].as_str();
    if value["active"] == Value::Bool(false) || state == Some("inactive") {
        return Ok(Vec::new());
    }
    let limits = value["limits"].as_object().ok_or_else(unknown)?;
    Ok(limits
        .iter()
        .filter_map(|(name, limit)| nanogpt_window(name, limit.as_u64()?, value.as_object()?))
        .collect())
}

fn nanogpt_window(name: &str, limit: u64, answer: &Map<String, Value>) -> Option<Polled> {
    let counter = answer.get(name)?.as_object()?;
    if counter.get("degraded").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let used = counter.get("used").and_then(Value::as_f64);
    let used_percent = match counter.get("percentUsed").and_then(Value::as_f64) {
        Some(fraction) => fraction * 100.,
        None if limit > 0 => used? / limit as f64 * 100.,
        None => return None,
    };
    let (kind, minutes, rest) = if let Some(rest) = name.strip_prefix("daily") {
        (WindowKind::Daily, Some(1_440), rest)
    } else if let Some(rest) = name.strip_prefix("weekly") {
        (WindowKind::Weekly, Some(10_080), rest)
    } else if let Some(rest) = name.strip_prefix("monthly") {
        (WindowKind::Monthly, None, rest)
    } else {
        (WindowKind::Other(plain_name(name)?), None, "")
    };
    let unit = match rest {
        _ if rest.ends_with("Tokens") => Some(UsageUnit::Tokens),
        _ if rest.ends_with("Images") => Some(UsageUnit::Images),
        _ if rest.ends_with("Requests") => Some(UsageUnit::Requests),
        _ => None,
    };
    let amount = unit.zip(used).map(|(unit, used)| WindowAmount {
        used: used.max(0.).round() as u64,
        limit,
        unit,
    });
    let reset = counter
        .get("resetAt")
        .and_then(Value::as_u64)
        .and_then(|ms| until_unix(ms / 1_000));
    Some(Polled {
        kind,
        minutes,
        used_percent,
        amount,
        reset,
    })
}

/// OpenRouter's key, from the answer the balance read already has: a key with a spending
/// limit that resets each day, week or month has that window, in dollars. OpenRouter
/// gives the period but not the time it resets, so none is given here either.
/// https://openrouter.ai/docs/api-reference/limits
pub(super) fn openrouter(value: &Value) -> Vec<Polled> {
    let data = &value["data"];
    let (Some(limit), Some(left)) = (data["limit"].as_f64(), data["limit_remaining"].as_f64())
    else {
        return Vec::new();
    };
    let (kind, minutes) = match data["limit_reset"].as_str() {
        Some("daily") => (WindowKind::Daily, Some(1_440)),
        Some("weekly") => (WindowKind::Weekly, Some(10_080)),
        Some("monthly") => (WindowKind::Monthly, None),
        _ => return Vec::new(),
    };
    if !(limit.is_finite() && left.is_finite() && limit > 0.) {
        return Vec::new();
    }
    let used = (limit - left).clamp(0., limit);
    let cents = |dollars: f64| (dollars * 100.).round() as u64;
    vec![Polled {
        kind,
        minutes,
        used_percent: used / limit * 100.,
        amount: Some(WindowAmount {
            used: cents(used),
            limit: cents(limit),
            unit: UsageUnit::UsdCents,
        }),
        reset: None,
    }]
}

/// A name the provider gave, as plain words: `searchRequests` is kept, anything with
/// other characters or too long is not shown.
fn plain_name(name: &str) -> Option<String> {
    (!name.is_empty()
        && name.len() <= MAX_NAME
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    .then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    pub(super) fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }

    /// The example of https://docs.nano-gpt.com/api-reference/management-api, with the
    /// resets moved to the future.
    fn nanogpt_example() -> Value {
        let in_hours = |hours: u64| now_ms() + hours * 3_600_000;
        json!({"active": true, "state": "active",
            "limits": {"dailyInputTokens": 1000000, "weeklyInputTokens": 6000000,
                "dailyImages": 10},
            "dailyInputTokens": {"used": 250000, "remaining": 750000, "percentUsed": 0.25,
                "resetAt": in_hours(5)},
            "weeklyInputTokens": {"used": 1500000, "remaining": 4500000, "percentUsed": 0.25,
                "resetAt": in_hours(50)},
            "dailyImages": {"used": 2, "remaining": 8, "percentUsed": 0.2,
                "resetAt": in_hours(5)},
            "period": {"currentPeriodEnd": "2026-10-05T00:00:00.000Z"}})
    }

    #[test]
    fn reads_the_nanogpt_subscription_windows() {
        let windows = nanogpt(&nanogpt_example()).unwrap();
        let find = |kind: WindowKind, unit| {
            windows
                .iter()
                .find(|w| w.kind == kind && w.amount.map(|a| a.unit) == Some(unit))
                .unwrap_or_else(|| panic!("{kind:?} {unit:?} in {windows:?}"))
        };
        let day = find(WindowKind::Daily, UsageUnit::Tokens);
        assert_eq!((day.minutes, day.used_percent), (Some(1_440), 25.));
        assert_eq!(
            day.amount.map(|a| (a.used, a.limit)),
            Some((250_000, 1_000_000))
        );
        assert!(day.reset.unwrap().as_secs().abs_diff(5 * 3_600) <= 2);
        let week = find(WindowKind::Weekly, UsageUnit::Tokens);
        assert_eq!(week.amount.map(|a| a.limit), Some(6_000_000));
        let images = find(WindowKind::Daily, UsageUnit::Images);
        assert_eq!(images.amount.map(|a| (a.used, a.limit)), Some((2, 10)));
        assert_eq!(windows.len(), 3);

        // Through the account, as the clients see them.
        let account = Account::of(
            &serde_json::from_value(json!({"base_url": "https://nanogpt-fixture.example/v1"}))
                .unwrap(),
        );
        account.note_polled(windows);
        let plan = account.limits().unwrap().plan;
        let day = plan.iter().find(|w| w.short() == "day").unwrap();
        assert_eq!(day.used_percent, 25);
        assert_eq!(
            day.source,
            Some(dusk_protocol::model::WindowSource::Endpoint)
        );
        assert_eq!(day.amount_text().as_deref(), Some("250k of 1M tokens"));
        assert!(matches!(day.resets_in, Some(17_990..=18_000)));
        // The next answer replaces the windows as a whole.
        account.note_polled(Vec::new());
        assert!(account.limits().is_none_or(|limits| limits.plan.is_empty()));
    }

    #[test]
    fn nanogpt_leaves_out_what_it_cannot_count() {
        let mut answer = nanogpt_example();
        // Not configured, degraded counters, and an inactive subscription.
        answer["limits"]["dailyImages"] = Value::Null;
        answer["weeklyInputTokens"] =
            json!({"used": null, "remaining": null, "percentUsed": null, "degraded": true});
        let windows = nanogpt(&answer).unwrap();
        assert_eq!(windows.len(), 1, "{windows:?}");
        assert_eq!(windows[0].kind, WindowKind::Daily);

        let over = json!({"limits": {"dailyInputTokens": 100},
            "dailyInputTokens": {"used": 130, "percentUsed": 1.3}});
        let windows = nanogpt(&over).unwrap();
        assert_eq!((windows[0].used_percent, windows[0].reset), (130., None));

        let inactive = json!({"active": false, "state": "inactive", "limits": {}});
        assert!(nanogpt(&inactive).unwrap().is_empty());
        assert!(nanogpt(&json!({"error": "no"})).is_err());

        let odd = json!({"limits": {"<b>x</b>": 5}, "<b>x</b>": {"used": 1, "percentUsed": 0.2}});
        assert!(nanogpt(&odd).unwrap().is_empty());
    }

    #[test]
    fn reads_an_openrouter_key_limit_as_a_window_in_dollars() {
        // https://openrouter.ai/docs/api-reference/limits
        let key = json!({"data": {"label": "sk-or-...6ed", "limit": 500, "limit_reset": "weekly",
            "limit_remaining": 406.54, "include_byok_in_limit": false, "usage": 420.01,
            "usage_daily": 93.46, "usage_weekly": 93.46, "usage_monthly": 420.01,
            "is_free_tier": false}});
        let windows = openrouter(&key);
        let [week] = windows.as_slice() else {
            panic!("{windows:?}")
        };
        assert_eq!(
            (week.kind.clone(), week.minutes),
            (WindowKind::Weekly, Some(10_080))
        );
        assert_eq!(
            week.amount,
            Some(WindowAmount {
                used: 9_346,
                limit: 50_000,
                unit: UsageUnit::UsdCents
            })
        );
        assert!((week.used_percent - 18.692).abs() < 0.001);
        assert_eq!(week.reset, None);

        let unlimited = json!({"data": {"limit": null, "limit_remaining": null,
            "limit_reset": null}});
        assert!(openrouter(&unlimited).is_empty());
        let no_reset = json!({"data": {"limit": 10, "limit_remaining": 4, "limit_reset": null}});
        assert!(openrouter(&no_reset).is_empty());
    }

    #[test]
    fn only_known_hosts_are_asked_for_usage() {
        let at = |url: &str| api(&serde_json::from_value(json!({"base_url": url})).unwrap());
        for (url, expected) in [
            ("https://nano-gpt.com/api/v1", UsageApi::Nanogpt),
            ("https://api.z.ai/api/coding/paas/v4", UsageApi::Zai),
            ("https://api.z.ai/api/anthropic", UsageApi::Zai),
            ("https://open.bigmodel.cn/api/coding/paas/v4", UsageApi::Zai),
            ("https://llm.chutes.ai/v1", UsageApi::Chutes),
            ("https://api.synthetic.new/openai/v1", UsageApi::Synthetic),
            ("https://api.kimi.com/coding/v1", UsageApi::Kimi),
            ("https://api.minimax.io/anthropic", UsageApi::Minimax),
            ("https://api.minimaxi.com/v1", UsageApi::Minimax),
        ] {
            assert_eq!(at(url), Some(expected), "{url}");
        }
        for url in [
            "https://nano-gpt.com.evil.example/api/v1",
            "https://api.z.ai.evil.example/api/anthropic",
            "https://evil.z.ai/api/anthropic",
            "https://z.ai/api/anthropic",
            "https://llm.chutes.ai.evil.example/v1",
            "https://api.chutes.ai/v1",
            "https://evil-llm.chutes.ai/v1",
            "https://api.synthetic.new.evil.example/v1",
            "https://kimi.com/coding/v1",
            "https://user.kimi.com/coding/v1",
            "https://api.moonshot.ai/v1",
            "https://api.minimax.io.evil.example/v1",
            "https://www.minimax.io/v1",
            "https://api-minimax.io/v1",
            "https://user:pass@evil.example/?api.kimi.com",
        ] {
            assert_eq!(at(url), None, "{url}");
        }
    }

    #[test]
    fn numbers_from_undocumented_answers_are_read_with_care() {
        assert_eq!(number(&json!(12.5)), Some(12.5));
        assert_eq!(number(&json!(" 7 ")), Some(7.));
        for odd in [
            json!("NaN"),
            json!("inf"),
            json!("1e999"),
            json!(true),
            json!(null),
            json!([1]),
        ] {
            assert_eq!(number(&odd), None, "{odd}");
        }
        assert_eq!(count(&json!("5")), Some(5));
        assert_eq!(count(&json!(-1)), None);
        assert_eq!(count(&json!(1.5)), None);
        let in_an_hour = now_ms() / 1_000 + 3_600;
        for stamp in [json!(in_an_hour), json!(in_an_hour * 1_000)] {
            assert!(until_unix_any(&stamp).unwrap().as_secs().abs_diff(3_600) <= 2);
        }
        assert_eq!(
            until_rfc3339(&json!("2000-01-01T00:00:00Z")),
            Some(Duration::ZERO)
        );
        assert_eq!(until_rfc3339(&json!("tomorrow")), None);
    }
}
