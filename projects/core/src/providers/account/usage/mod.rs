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
use serde_json::Value;

use crate::config::ProviderConfig;

use super::balance::{Ask, ask_json, ask_json_at};
use super::limits::{Account, Polled, WindowAmount, WindowKind, until_unix};
use dusk_protocol::model::UsageUnit;

const TIMEOUT: Duration = Duration::from_secs(10);

/// The usage endpoints a plain API key may read. They are not in their provider's
/// documentation and are known only from other open-source clients, so their readers
/// take nothing on trust: whatever does not parse is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UsageApi {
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
/// answer, and clears what was said before, since a failure may mean the endpoint
/// changed.
pub async fn fetch(settings: &ProviderConfig) {
    let Some(api) = api(settings) else { return };
    let error = match tokio::time::timeout(TIMEOUT, read(settings, api)).await {
        Ok(Ok(windows)) => return Account::of(settings).note_polled(windows),
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "no answer in time".to_owned(),
    };
    tracing::debug!("provider usage windows not read ({api:?}): {error}");
    Account::of(settings).note_polled(Vec::new());
}

async fn read(settings: &ProviderConfig, api: UsageApi) -> Result<Vec<Polled>> {
    let get = |path, ask| async move {
        ask_json(settings, path, ask, "the usage")
            .await
            .map(|(value, _)| value)
    };
    match api {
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
            "https://nano-gpt.com/api/v1",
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
