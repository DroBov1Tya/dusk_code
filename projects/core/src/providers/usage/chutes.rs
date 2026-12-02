//! Chutes' daily request quota. The chat API is on `llm.chutes.ai`, but the quota is on
//! `api.chutes.ai`, the account API of the same company; the key goes there only, at
//! this fixed URL, and only for a provider whose base URL is `llm.chutes.ai`. The
//! endpoint is not in Chutes' documentation; it is read as these open-source clients
//! read it:
//! - https://github.com/PVLPM/opencode-quota-gui/blob/main/src/lib/chutes.ts
//! - https://github.com/Mirrowel/LLM-API-Key-Proxy/blob/main/src/rotator_library/providers/utilities/chutes_quota_tracker.py
//! - https://github.com/tokentopapp/tokentop/blob/main/src/plugins/providers/chutes.ts
//!
//! A bearer key; the answer is `{quota, used}`, the requests of the day allowed and
//! used. It gives no reset time (the clients above assume midnight UTC), so none is
//! shown.

use anyhow::Result;
use serde_json::Value;

use super::{Polled, UsageUnit, WindowAmount, WindowKind, number, unknown};

pub(super) const URL: &str = "https://api.chutes.ai/users/me/quota_usage/me";

pub(super) fn parse(value: &Value) -> Result<Vec<Polled>> {
    let quota = number(&value["quota"]).ok_or_else(unknown)?;
    let used = number(&value["used"]).ok_or_else(unknown)?;
    // No quota is no plan with a daily limit, not a used-up one.
    if quota <= 0. || used < 0. {
        return Ok(Vec::new());
    }
    Ok(vec![Polled {
        kind: WindowKind::Daily,
        minutes: Some(1_440),
        used_percent: used / quota * 100.,
        amount: Some(WindowAmount {
            used: used.round() as u64,
            limit: quota.round() as u64,
            unit: UsageUnit::Requests,
        }),
        reset: None,
    }])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_the_daily_requests() {
        // The shape of LLM-API-Key-Proxy's docstring: an int quota and a float used.
        let windows = parse(&json!({"quota": 300, "used": 45.0})).unwrap();
        let [day] = windows.as_slice() else {
            panic!("{windows:?}")
        };
        assert_eq!(
            (&day.kind, day.minutes, day.used_percent),
            (&WindowKind::Daily, Some(1_440), 15.)
        );
        assert_eq!(
            day.amount,
            Some(WindowAmount {
                used: 45,
                limit: 300,
                unit: UsageUnit::Requests
            })
        );
        assert_eq!(day.reset, None);
    }

    #[test]
    fn leaves_out_what_it_cannot_read() {
        assert!(parse(&json!({"quota": 0, "used": 0})).unwrap().is_empty());
        assert!(
            parse(&json!({"quota": 300, "used": -1}))
                .unwrap()
                .is_empty()
        );
        assert!(parse(&json!({"quota": "many", "used": 1})).is_err());
        assert!(parse(&json!({"quota": 300})).is_err());
        assert!(parse(&json!({"detail": "Not authenticated"})).is_err());
    }
}
