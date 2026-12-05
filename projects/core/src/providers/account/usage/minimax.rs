//! MiniMax's coding plan, international (`api.minimax.io`) and Chinese
//! (`api.minimaxi.com`). The endpoint is on the API host itself and is read as these
//! open-source clients read it:
//! - https://github.com/MiniMax-AI/cli/blob/main/src/utils/quota.ts (MiniMax's own CLI,
//!   with its fixture test/fixtures/quota-response.json)
//! - https://github.com/Yeachan-Heo/oh-my-claudecode/blob/main/src/hud/usage-api.ts
//! - https://github.com/onllm-dev/onWatch/blob/main/docs/MINIMAX_SETUP.md
//!
//! A bearer key; the answer is `{base_resp: {status_code}, model_remains: [...]}`, one
//! entry per model. The coding model (`MiniMax-M*`) has an interval window from
//! `start_time` to `end_time` (Unix ms; five hours) and a weekly one, each with a
//! `*_total_count` of prompts and a `*_usage_count`. Despite its name that count is what
//! is left, except in newer answers where it is what is used: MiniMax's CLI tells the
//! two apart by the `*_remaining_percent` beside it, and this reader does the same. A
//! total of zero means no such limit.

use anyhow::{Result, ensure};
use serde_json::Value;

use super::{Polled, UsageUnit, WindowAmount, count, kind_of, number, unknown, until_unix_any};

pub(super) const PATH: &str = "/v1/api/openplatform/coding_plan/remains";

/// How far the share a count implies may be from the share given, in percent points.
const PERCENT_MATCH: f64 = 1.;

pub(super) fn parse(value: &Value) -> Result<Vec<Polled>> {
    let status = &value["base_resp"]["status_code"];
    ensure!(status.is_null() || count(status) == Some(0), unknown());
    let models = value["model_remains"].as_array().ok_or_else(unknown)?;
    let Some(coding) = models.iter().find(|model| {
        model["model_name"]
            .as_str()
            .is_some_and(|name| name.to_ascii_lowercase().starts_with("minimax-m"))
    }) else {
        return Ok(Vec::new());
    };
    let interval = window(coding, "current_interval", "start_time", "end_time");
    let week = window(
        coding,
        "current_weekly",
        "weekly_start_time",
        "weekly_end_time",
    );
    Ok(interval.into_iter().chain(week).collect())
}

fn window(model: &Value, prefix: &str, start: &str, end: &str) -> Option<Polled> {
    let field = |name: &str| &model[format!("{prefix}_{name}")];
    let total = count(field("total_count")).filter(|total| *total > 0)?;
    let reported = count(field("usage_count")).filter(|reported| *reported <= total)?;
    let left = match number(field("remaining_percent")) {
        None => reported,
        Some(percent) => {
            let as_left = (reported as f64 / total as f64 * 100. - percent).abs();
            let as_used = ((total - reported) as f64 / total as f64 * 100. - percent).abs();
            if as_left.min(as_used) > PERCENT_MATCH {
                return None;
            }
            if as_used < as_left {
                total - reported
            } else {
                reported
            }
        }
    };
    let (from, to) = (count(&model[start])?, count(&model[end])?);
    let minutes = to.checked_sub(from)? / 60_000;
    let used = total - left;
    Some(Polled {
        kind: kind_of(minutes)?,
        minutes: Some(minutes),
        used_percent: used as f64 / total as f64 * 100.,
        amount: Some(WindowAmount {
            used,
            limit: total,
            unit: UsageUnit::Requests,
        }),
        reset: until_unix_any(&model[end]),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// MiniMax's CLI fixture test/fixtures/quota-response.json, with the times moved so
    /// the interval ends in an hour and the week in two days.
    fn fixture() -> Value {
        let now = super::super::tests::now_ms();
        let (end, week_end) = (now + 3_600_000, now + 2 * 86_400_000);
        json!({
            "base_resp": {"status_code": 0, "status_msg": "success"},
            "model_remains": [
                {"model_name": "MiniMax-M*", "start_time": end - 18_000_000, "end_time": end,
                    "remains_time": 3_600_000, "current_interval_total_count": 1500,
                    "current_interval_usage_count": 228, "current_weekly_total_count": 0,
                    "current_weekly_usage_count": 0, "weekly_start_time": week_end - 604_800_000,
                    "weekly_end_time": week_end, "weekly_remains_time": 172_800_000},
                {"model_name": "speech-hd", "start_time": 1776355200000u64,
                    "end_time": 1776441600000u64, "remains_time": 75551954,
                    "current_interval_total_count": 9000, "current_interval_usage_count": 0,
                    "current_weekly_total_count": 63000, "current_weekly_usage_count": 0,
                    "weekly_start_time": 1776009600000u64, "weekly_end_time": 1776614400000u64,
                    "weekly_remains_time": 248351954}
            ]
        })
    }

    #[test]
    fn reads_the_coding_model_counts_as_left() {
        let windows = parse(&fixture()).unwrap();
        // The week's total is zero: no weekly limit on this plan.
        let [five] = windows.as_slice() else {
            panic!("{windows:?}")
        };
        assert_eq!(
            (&five.kind, five.minutes),
            (&super::super::WindowKind::FiveHour, Some(300))
        );
        assert_eq!(
            five.amount,
            Some(WindowAmount {
                used: 1_272,
                limit: 1_500,
                unit: UsageUnit::Requests
            })
        );
        assert!((five.used_percent - 84.8).abs() < 1e-9);
        assert!(five.reset.unwrap().as_secs().abs_diff(3_600) <= 2);
    }

    #[test]
    fn the_remaining_percent_says_which_way_the_count_goes() {
        let mut answer = fixture();
        let coding = &mut answer["model_remains"][0];
        coding["current_weekly_total_count"] = json!(1000);
        coding["current_weekly_usage_count"] = json!(100);
        // 100 of 1000 used leaves 90%.
        coding["current_weekly_remaining_percent"] = json!(90);
        // A share that fits neither reading drops the window.
        coding["current_interval_remaining_percent"] = json!(50);
        let windows = parse(&answer).unwrap();
        let [week] = windows.as_slice() else {
            panic!("{windows:?}")
        };
        assert_eq!(week.kind, super::super::WindowKind::Weekly);
        assert_eq!(week.amount.map(|a| a.used), Some(100));
    }

    #[test]
    fn leaves_out_what_it_cannot_read() {
        let mut answer = fixture();
        answer["model_remains"][0]["current_interval_usage_count"] = json!(2000);
        assert!(parse(&answer).unwrap().is_empty());
        answer["model_remains"][0]["current_interval_usage_count"] = json!("x");
        assert!(parse(&answer).unwrap().is_empty());

        let refused = json!({"base_resp": {"status_code": 1004, "status_msg": "auth failed"}});
        assert!(parse(&refused).is_err());
        assert!(parse(&json!({"base_resp": {"status_code": 0}})).is_err());
        let other = json!({"model_remains": [{"model_name": "image-01"}]});
        assert!(parse(&other).unwrap().is_empty());
    }
}
