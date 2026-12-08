//! Money left on a provider account, where a plain API key may read it. The request goes
//! only to the provider's own host, with its own key; admin keys are never asked for.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use reqwest::{StatusCode, Url};
use serde_json::Value;

use crate::config::{BalanceApi, ProviderConfig};

use super::super::transport::http;
use super::{limits::Account, usage};

pub use dusk_protocol::model::Balance;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY_BYTES: usize = 64 * 1024;

/// The configured endpoint, or the one a known host has. NanoGPT's is read by its
/// plugin now, so a config that still names it asks nothing here.
pub fn api(settings: &ProviderConfig) -> Option<BalanceApi> {
    let api = settings.balance.or_else(|| {
        let host = Url::parse(&settings.base_url).ok()?.host_str()?.to_owned();
        match host.as_str() {
            "api.deepseek.com" => Some(BalanceApi::Deepseek),
            "api.moonshot.ai" | "api.moonshot.cn" => Some(BalanceApi::Kimi),
            "openrouter.ai" => Some(BalanceApi::Openrouter),
            _ => None,
        }
    });
    api.filter(|api| *api != BalanceApi::Nanogpt)
}

/// None when the provider has no balance endpoint.
pub async fn fetch(settings: &ProviderConfig) -> Option<Result<Balance, String>> {
    let api = api(settings)?;
    let read = tokio::time::timeout(TIMEOUT, read(settings, api)).await;
    Some(match read {
        Ok(Ok(balance)) => Ok(balance),
        Ok(Err(error)) => Err(format!("{error:#}")),
        Err(_) => Err("no answer in time".into()),
    })
}

async fn read(settings: &ProviderConfig, api: BalanceApi) -> Result<Balance> {
    let (path, ask) = match api {
        BalanceApi::Deepseek => ("/user/balance", Ask::Get),
        BalanceApi::Kimi => ("/v1/users/me/balance", Ask::Get),
        BalanceApi::Openrouter => ("/api/v1/key", Ask::Get),
        BalanceApi::Litellm => ("/key/info", Ask::Get),
        BalanceApi::Nanogpt => anyhow::bail!("the NanoGPT plugin reads this balance"),
    };
    let (value, host) = ask_json(settings, path, ask, "the balance").await?;
    let balance = parse(api, &value, &host)?;
    // The key's own limits come in the same answer, so they cost no request of their own.
    if api == BalanceApi::Openrouter {
        Account::of(settings).note_polled(usage::openrouter(&value));
    }
    Ok(balance)
}

/// How a provider's account endpoint is asked.
#[derive(Clone, Copy)]
pub(super) enum Ask {
    /// GET with the key as a bearer token.
    Get,
    /// GET with the key alone in `Authorization`, without `Bearer`, as Z.ai's usage
    /// wants it.
    GetWithPlainKey,
}

/// The JSON answer of `path` on the provider's own host, and that host. `what` names
/// what is read, for the error when the key may not read it.
pub(super) async fn ask_json(
    settings: &ProviderConfig,
    path: &str,
    ask: Ask,
    what: &str,
) -> Result<(Value, String)> {
    let base = http::base_url(&settings.base_url, settings.allow_http)?;
    // Same scheme, host and port as the base URL, so the key goes nowhere else.
    let url = base.join(path).context("invalid account URL")?;
    let value = ask_json_at(settings, url, ask, what).await?;
    Ok((value, base.host_str().unwrap_or_default().to_owned()))
}

/// The JSON answer of `url`, asked with the provider's key. The caller vouches that
/// `url` belongs to the provider; redirects are never followed, so the key stays there.
pub(super) async fn ask_json_at(
    settings: &ProviderConfig,
    url: Url,
    ask: Ask,
    what: &str,
) -> Result<Value> {
    let client = http::client()?;
    let key = &settings.api_key.0;
    let request = match ask {
        Ask::Get => {
            let request = client.get(url);
            match key.is_empty() {
                true => request,
                false => request.bearer_auth(key),
            }
        }
        Ask::GetWithPlainKey => {
            let request = client.get(url);
            match http::sensitive_header(key, "")? {
                Some(value) => request.header(reqwest::header::AUTHORIZATION, value),
                None => request,
            }
        }
    };
    let response = request
        .send()
        .await
        .map_err(|_| anyhow!("cannot reach the provider"))?;
    let status = response.status();
    ensure!(
        status != StatusCode::UNAUTHORIZED && status != StatusCode::FORBIDDEN,
        "the key may not read {what}"
    );
    ensure!(status.is_success(), "the provider answered {status}");
    // Read with a cap while it arrives: the timeout bounds time, not memory.
    let body = crate::net::read_limited(response, MAX_BODY_BYTES)
        .await
        .map_err(|error| error.about("the provider's answer"))?;
    serde_json::from_slice(&body).map_err(|_| anyhow!("the answer is not JSON"))
}

fn parse(api: BalanceApi, value: &Value, host: &str) -> Result<Balance> {
    let unknown = || anyhow!("the answer has no balance in the expected place");
    match api {
        BalanceApi::Deepseek => {
            let first = value["balance_infos"].get(0).ok_or_else(unknown)?;
            Ok(Balance {
                left: Some(decimal(&first["total_balance"]).ok_or_else(unknown)?),
                currency: currency(&first["currency"]).ok_or_else(unknown)?,
            })
        }
        BalanceApi::Kimi => Ok(Balance {
            left: Some(decimal(&value["data"]["available_balance"]).ok_or_else(unknown)?),
            // The Chinese platform bills in yuan, the international one in dollars.
            currency: if host.ends_with(".cn") { "CNY" } else { "USD" }.into(),
        }),
        BalanceApi::Openrouter => {
            let data = &value["data"];
            ensure!(data.is_object(), unknown());
            Ok(Balance {
                left: optional_decimal(&data["limit_remaining"]).ok_or_else(unknown)?,
                currency: "USD".into(),
            })
        }
        BalanceApi::Litellm => {
            let info = &value["info"];
            let spend = info["spend"].as_f64().unwrap_or(0.0);
            let left = match &info["max_budget"] {
                Value::Null => None,
                budget => {
                    let budget = budget.as_f64().ok_or_else(unknown)?;
                    Some(format!("{:.2}", (budget - spend).max(0.0)))
                }
            };
            ensure!(info.is_object(), unknown());
            Ok(Balance {
                left,
                currency: "USD".into(),
            })
        }
        BalanceApi::Nanogpt => Err(unknown()),
    }
}

/// A balance a plugin gave, when its number and currency are plain enough to show.
pub(in crate::providers) fn checked(balance: Balance) -> Option<Balance> {
    let left = match balance.left {
        Some(left) => Some(decimal(&Value::String(left))?),
        None => None,
    };
    Some(Balance {
        left,
        currency: currency(&Value::String(balance.currency))?,
    })
}

/// A number or a numeric string; anything else from the server is refused, since the
/// text is shown as it is.
fn decimal(value: &Value) -> Option<String> {
    let text = match value {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.trim().to_owned(),
        _ => return None,
    };
    let numeric = !text.is_empty()
        && text.len() <= 32
        && text.parse::<f64>().is_ok_and(f64::is_finite)
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-');
    numeric.then_some(text)
}

/// Null means no limit.
fn optional_decimal(value: &Value) -> Option<Option<String>> {
    match value {
        Value::Null => Some(None),
        other => decimal(other).map(Some),
    }
}

fn currency(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    (!text.is_empty() && text.len() <= 5 && text.chars().all(|c| c.is_ascii_uppercase()))
        .then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_each_provider_answer_and_refuses_odd_text() {
        let deepseek = json!({"is_available": true, "balance_infos": [
            {"currency": "CNY", "total_balance": "110.00", "granted_balance": "10.00"}]});
        let balance = parse(BalanceApi::Deepseek, &deepseek, "api.deepseek.com").unwrap();
        assert_eq!(balance.text(), "110.00 CNY");

        let kimi = json!({"code": 0, "data": {"available_balance": 49.5}});
        let balance = parse(BalanceApi::Kimi, &kimi, "api.moonshot.ai").unwrap();
        assert_eq!(balance.text(), "49.5 USD");

        let open = json!({"data": {"limit": null, "limit_remaining": null, "usage": 2.5}});
        let balance = parse(BalanceApi::Openrouter, &open, "openrouter.ai").unwrap();
        assert_eq!(balance.text(), "no limit");

        let litellm = json!({"info": {"spend": 2.5, "max_budget": 10.0}});
        let balance = parse(BalanceApi::Litellm, &litellm, "proxy").unwrap();
        assert_eq!(balance.text(), "7.50 USD");

        let injected = json!({"balance_infos": [
            {"currency": "USD", "total_balance": "1\u{1b}[31m"}]});
        assert!(parse(BalanceApi::Deepseek, &injected, "api.deepseek.com").is_err());
        let currency = json!({"balance_infos": [{"currency": "<b>", "total_balance": "1"}]});
        assert!(parse(BalanceApi::Deepseek, &currency, "api.deepseek.com").is_err());
    }

    #[test]
    fn only_known_hosts_get_a_balance_without_config() {
        let mut settings: ProviderConfig =
            serde_json::from_value(json!({"base_url": "https://api.deepseek.com"})).unwrap();
        assert_eq!(api(&settings), Some(BalanceApi::Deepseek));
        settings.base_url = "https://api.deepseek.com.evil.example/v1".into();
        assert_eq!(api(&settings), None);
        // NanoGPT's moved to its plugin: its host and a config naming it ask nothing.
        settings.base_url = "https://nano-gpt.com/api/v1".into();
        assert_eq!(api(&settings), None);
        settings.balance = Some(BalanceApi::Nanogpt);
        assert_eq!(api(&settings), None);
    }

    #[test]
    fn a_plugins_balance_is_shown_only_as_a_number_and_a_currency() {
        let given = |left: Option<&str>, currency: &str| Balance {
            left: left.map(str::to_owned),
            currency: currency.into(),
        };
        let shown = checked(given(Some("12.40"), "USD")).unwrap();
        assert_eq!(shown.text(), "12.40 USD");
        assert_eq!(checked(given(None, "USD")).unwrap().text(), "no limit");
        assert!(checked(given(Some("1\u{1b}[31m"), "USD")).is_none());
        assert!(checked(given(Some("1"), "<b>")).is_none());
    }
}
