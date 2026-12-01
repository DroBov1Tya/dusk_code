//! Kimi's coding plan (Kimi For Coding, on `api.kimi.com`, not the Moonshot platform).
//! The usage endpoint is on the API host itself; it is what Moonshot's own kimi-code CLI
//! asks, and is read as these open-source clients read it:
//! - https://github.com/Yeachan-Heo/oh-my-claudecode/blob/main/src/hud/usage-api.ts
//! - https://github.com/getagentseal/codeburn/blob/main/src/quota/kimi.ts (and its
//!   fixtures in app/electron/quota/kimi.test.ts)
//!
//! A bearer key; the answer has `usage`, the plan's weekly quota, and `limits[]`, each a
//! `window` of `duration` and `timeUnit` (`TIME_UNIT_MINUTE`, 300 for five hours) with a
//! `detail`. A quota has `limit`, `used` or `remaining` (numbers that may come as
//! strings) and `resetTime`, an RFC 3339 time. What the counts count is not known, so
//! only the share is shown.

use anyhow::{Result, ensure};
use serde_json::Value;

use super::{Polled, WindowKind, kind_of, number, unknown, until_rfc3339};

pub(super) const PATH: &str = "/coding/v1/usages";

pub(super) fn parse(value: &Value) -> Result<Vec<Polled>> {
    let limits = value["limits"].as_array();
    ensure!(value["usage"].is_object() || limits.is_some(), unknown());
    let week = quota(&value["usage"], WindowKind::Weekly, 10_080);
    let windows = limits.into_iter().flatten().filter_map(|limit| {
        let minutes = minutes(&limit["window"])?;
        quota(&limit["detail"], kind_of(minutes)?, minutes)
    });
    Ok(week.into_iter().chain(windows).collect())
}

fn minutes(window: &Value) -> Option<u64> {
    let duration = super::count(&window["duration"]).filter(|d| *d > 0)?;
    let per = match window["timeUnit"].as_str()? {
        "TIME_UNIT_MINUTE" => 1,
        "TIME_UNIT_HOUR" => 60,
        "TIME_UNIT_DAY" => 1_440,
        _ => return None,
    };
    duration.checked_mul(per)
}

fn quota(row: &Value, kind: WindowKind, minutes: u64) -> Option<Polled> {
    let limit = number(&row["limit"]).filter(|limit| *limit > 0.)?;
    let used = match number(&row["used"]) {
        Some(used) => used,
        None => limit - number(&row["remaining"])?,
    };
    Some(Polled {
        kind,
        minutes: Some(minutes),
        used_percent: used.max(0.) / limit * 100.,
        amount: None,
        reset: until_rfc3339(&row["resetTime"]),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// codeburn's live-shaped fixture, with the resets moved to the future.
    #[test]
    fn reads_the_week_and_the_five_hours() {
        let at = |hours| (chrono::Utc::now() + chrono::Duration::hours(hours)).to_rfc3339();
        let body = json!({
            "user": {"userId": "x", "region": "REGION_OVERSEA",
                "membership": {"level": "LEVEL_INTERMEDIATE"}},
            "usage": {"limit": "100", "used": "5", "remaining": "95", "resetTime": at(100)},
            "limits": [{"window": {"duration": 300, "timeUnit": "TIME_UNIT_MINUTE"},
                "detail": {"limit": "100", "remaining": "98", "resetTime": at(3)}}],
            "parallel": {"limit": "20"}
        });
        let windows = parse(&body).unwrap();
        let [week, five] = windows.as_slice() else {
            panic!("{windows:?}")
        };
        assert_eq!(
            (&week.kind, week.minutes, week.used_percent),
            (&WindowKind::Weekly, Some(10_080), 5.)
        );
        assert!(week.reset.unwrap().as_secs().abs_diff(100 * 3_600) <= 2);
        assert_eq!(
            (&five.kind, five.minutes, five.used_percent),
            (&WindowKind::FiveHour, Some(300), 2.)
        );
        assert!(five.amount.is_none());
    }

    #[test]
    fn leaves_out_what_it_cannot_read() {
        // A nano-precision reset, as oh-my-claudecode notes they arrive.
        let nano = json!({"usage": {"limit": 100, "used": 40,
            "resetTime": "2999-01-01T00:00:00.628002123Z"}, "limits": []});
        let windows = parse(&nano).unwrap();
        assert_eq!(windows[0].used_percent, 40.);
        assert!(windows[0].reset.is_some());

        let odd = json!({"usage": {"limit": 0, "used": 0},
            "limits": [{"window": {"duration": 7, "timeUnit": "TIME_UNIT_FORTNIGHT"},
                "detail": {"limit": 10, "used": 1}},
                {"window": {"duration": 60, "timeUnit": "TIME_UNIT_MINUTE"},
                "detail": {"limit": 10, "used": 1}},
                {"window": {"duration": 300, "timeUnit": "TIME_UNIT_MINUTE"},
                "detail": {"limit": "ten"}}, null]});
        assert!(parse(&odd).unwrap().is_empty());
        assert!(parse(&json!({"error": {"type": "auth"}})).is_err());
    }
}
