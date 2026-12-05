//! Synthetic's plan. The quota endpoint is on the API host itself and is read as these
//! open-source clients read it:
//! - https://github.com/steipete/CodexBar/blob/main/docs/synthetic.md (and its fixtures
//!   in Tests/CodexBarTests/SyntheticProviderTests.swift)
//! - https://github.com/can1357/oh-my-pi/blob/main/packages/ai/src/usage/synthetic.ts
//! - https://github.com/vybestack/llxprt-code/blob/main/packages/providers/src/synthetic/usageInfo.ts
//!
//! A bearer key; the answer, at the root or under `data`, has:
//! - `planWeeklyLimit.percentRemaining`, from 0 to 100: the weekly credits left. It
//!   refills a little at `nextRegenAt` rather than resetting, so no reset is shown.
//! - `search.hourly` and the older `subscription`: `{limit, requests, renewsAt}`, the
//!   requests allowed and used and an RFC 3339 reset. `subscription` is retired once
//!   `planWeeklyLimit` is there, so it is read only without it.
//!
//! Older answers had `rollingFiveHourLimit` and `weeklyTokenLimit`, whose
//! `percentRemaining` came both as a fraction and in percent; they are not read.

use anyhow::{Result, ensure};
use serde_json::Value;

use super::{Polled, UsageUnit, WindowAmount, WindowKind, count, number, unknown, until_rfc3339};

pub(super) const PATH: &str = "/v2/quotas";

pub(super) fn parse(value: &Value) -> Result<Vec<Polled>> {
    let answer = if value["data"].is_object() {
        &value["data"]
    } else {
        value
    };
    let weekly = &answer["planWeeklyLimit"];
    let subscription = &answer["subscription"];
    let search = &answer["search"]["hourly"];
    ensure!(
        weekly.is_object() || subscription.is_object() || search.is_object(),
        unknown()
    );
    let mut windows = Vec::new();
    if weekly.is_object() {
        windows.extend(plan_week(weekly));
    } else {
        windows.extend(requests(
            subscription,
            WindowKind::Other("subscription".into()),
            None,
        ));
    }
    windows.extend(requests(
        search,
        WindowKind::Other("search".into()),
        Some(60),
    ));
    Ok(windows)
}

fn plan_week(limit: &Value) -> Option<Polled> {
    let left = number(&limit["percentRemaining"]).filter(|left| (0.0..=100.).contains(left))?;
    Some(Polled {
        kind: WindowKind::Weekly,
        minutes: Some(10_080),
        used_percent: 100. - left,
        amount: None,
        reset: None,
    })
}

fn requests(bucket: &Value, kind: WindowKind, minutes: Option<u64>) -> Option<Polled> {
    let limit = count(&bucket["limit"]).filter(|limit| *limit > 0)?;
    let used = number(&bucket["requests"]).filter(|used| *used >= 0.)?;
    Some(Polled {
        kind,
        minutes,
        used_percent: used / limit as f64 * 100.,
        amount: Some(WindowAmount {
            used: used.round() as u64,
            limit,
            unit: UsageUnit::Requests,
        }),
        reset: until_rfc3339(&bucket["renewsAt"]),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// CodexBar's "plan weekly quota ignores retired subscription" fixture, with the
    /// search reset moved to the future.
    fn current() -> Value {
        let soon = (chrono::Utc::now() + chrono::Duration::minutes(30)).to_rfc3339();
        json!({
            "subscription": {"limit": 500, "requests": 0, "renewsAt": "2026-10-31T15:15:05.743Z"},
            "search": {"hourly": {"limit": 250, "requests": 5, "renewsAt": soon}},
            "planWeeklyLimit": {"nextRegenAt": "2026-10-31T12:14:13.000Z",
                "percentRemaining": 99.47981765714286, "nextRegenPercent": 2}
        })
    }

    #[test]
    fn reads_the_week_and_the_hourly_searches() {
        for answer in [current(), json!({"data": current()})] {
            let windows = parse(&answer).unwrap();
            let [week, search] = windows.as_slice() else {
                panic!("{windows:?}")
            };
            assert_eq!(
                (&week.kind, week.minutes),
                (&WindowKind::Weekly, Some(10_080))
            );
            assert!((week.used_percent - 0.52018234285714).abs() < 1e-9);
            assert_eq!((week.amount, week.reset), (None, None));
            assert_eq!(search.kind, WindowKind::Other("search".into()));
            assert_eq!(
                search.amount,
                Some(WindowAmount {
                    used: 5,
                    limit: 250,
                    unit: UsageUnit::Requests
                })
            );
            assert!(search.reset.unwrap().as_secs().abs_diff(1_800) <= 2);
        }
    }

    #[test]
    fn reads_the_older_subscription_and_leaves_out_the_rest() {
        // llxprt-code's schema: no planWeeklyLimit, the subscription is the plan.
        let older = json!({"subscription": {"limit": 500, "requests": 10, "renewsAt": null},
            "search": {"hourly": null}, "toolCallDiscounts": null});
        let windows = parse(&older).unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].kind, WindowKind::Other("subscription".into()));
        assert_eq!((windows[0].used_percent, windows[0].reset), (2., None));

        let odd = json!({"planWeeklyLimit": {"percentRemaining": 140},
            "search": {"hourly": {"limit": "lots", "requests": 2}}});
        assert!(parse(&odd).unwrap().is_empty());
        // The retired shapes, whose scale is not certain.
        let legacy = json!({"rollingFiveHourLimit": {"percentRemaining": 0.75},
            "weeklyTokenLimit": {"percentRemaining": 0.98}});
        assert!(parse(&legacy).is_err());
        assert!(parse(&json!({"error": "unauthorized"})).is_err());
    }
}
