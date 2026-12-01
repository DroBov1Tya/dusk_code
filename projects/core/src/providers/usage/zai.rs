//! Z.ai's GLM Coding Plan, and the same plan on BigModel (open.bigmodel.cn). The usage
//! endpoint is on the API host itself and is not in Z.ai's documentation; it is read as
//! these open-source clients read it:
//! - https://github.com/getagentseal/codeburn/blob/main/src/quota/zai-plan.ts
//!   (and its fixtures in tests/quota-zai.test.ts)
//! - https://github.com/Yeachan-Heo/oh-my-claudecode/blob/main/src/hud/usage-api.ts
//! - https://github.com/steipete/CodexBar/blob/main/docs/zai.md
//!
//! The key goes alone in `Authorization`, without `Bearer`. The answer is
//! `{code, success, data: {limits: [...]}}`; each limit has a `type`, a window as `unit`
//! and `number` (3 and 5 is five hours, 6 and 1 a week), `percentage` used from 0 to
//! 100, `usage` (the limit) and `currentValue` (used), and `nextResetTime` in Unix ms.
//! `TIME_LIMIT` counts the plan's MCP tool calls. The counts' unit is not known, so
//! only the share is shown.

use anyhow::{Result, ensure};
use serde_json::Value;

use super::{Polled, WindowKind, number, unknown, until_unix_any};

pub(super) const PATH: &str = "/api/monitor/usage/quota/limit";

pub(super) fn parse(value: &Value) -> Result<Vec<Polled>> {
    ensure!(value["success"] != Value::Bool(false), unknown());
    let limits = value["data"]["limits"].as_array().ok_or_else(unknown)?;
    Ok(limits.iter().filter_map(window).collect())
}

fn window(limit: &Value) -> Option<Polled> {
    let (kind, minutes) = match limit["type"].as_str()? {
        "TOKENS_LIMIT" | "CREDIT_LIMIT" => {
            match (
                super::count(&limit["unit"])?,
                super::count(&limit["number"])?,
            ) {
                (3, 5) => (WindowKind::FiveHour, Some(300)),
                (6, 1) => (WindowKind::Weekly, Some(10_080)),
                _ => return None,
            }
        }
        "TIME_LIMIT" => (WindowKind::Other("MCP".into()), None),
        _ => return None,
    };
    let used_percent = match number(&limit["percentage"]) {
        Some(percent) => percent,
        None => {
            let total = number(&limit["usage"]).filter(|total| *total > 0.)?;
            number(&limit["currentValue"])? / total * 100.
        }
    };
    Some(Polled {
        kind,
        minutes,
        used_percent,
        amount: None,
        reset: until_unix_any(&limit["nextResetTime"]),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The success body of codeburn's tests/quota-zai.test.ts, the first reset moved to
    /// the future, and a TIME_LIMIT entry with the fields oh-my-claudecode reads.
    #[test]
    fn reads_the_five_hour_week_and_mcp_windows() {
        let soon = super::super::tests::now_ms() + 3_600_000;
        let body = json!({"code": 200, "success": true, "data": {"level": "pro", "limits": [
            {"type": "CREDIT_LIMIT", "unit": 3, "number": 5, "usage": 12000,
                "currentValue": 360, "percentage": 3, "nextResetTime": soon},
            {"type": "CREDIT_LIMIT", "unit": 6, "number": 1, "usage": 60000,
                "currentValue": 10800, "percentage": 18, "nextResetTime": 1_800_500_000_000u64},
            {"type": "TIME_LIMIT", "percentage": 25},
        ]}});
        let windows = parse(&body).unwrap();
        assert_eq!(windows.len(), 3, "{windows:?}");
        assert_eq!(
            (
                &windows[0].kind,
                windows[0].minutes,
                windows[0].used_percent
            ),
            (&WindowKind::FiveHour, Some(300), 3.)
        );
        assert!(windows[0].reset.unwrap().as_secs().abs_diff(3_600) <= 2);
        assert_eq!(
            (&windows[1].kind, windows[1].used_percent),
            (&WindowKind::Weekly, 18.)
        );
        assert_eq!(windows[2].kind, WindowKind::Other("MCP".into()));
        assert!(windows.iter().all(|w| w.amount.is_none()));
    }

    #[test]
    fn leaves_out_what_it_cannot_read() {
        // String numbers and a seconds reset, as codeburn's tests show they arrive.
        let strings = json!({"data": {"limits": [{"type": "TOKENS_LIMIT", "unit": "3",
            "number": "5", "usage": "2000", "currentValue": "500", "nextResetTime": "1800000000"}]}});
        let windows = parse(&strings).unwrap();
        assert_eq!(windows[0].used_percent, 25.);
        assert!(windows[0].reset.is_some());

        let odd = json!({"data": {"limits": [
            {"type": "CREDIT_LIMIT", "unit": 3, "number": 5},
            {"type": "CREDIT_LIMIT", "unit": 9, "number": 2, "percentage": 5},
            {"type": "TOKENS_LIMIT", "unit": 3, "number": 5, "percentage": "lots"},
            {"type": "NEW_LIMIT", "unit": 3, "number": 5, "percentage": 5},
            "text", null]}});
        assert!(parse(&odd).unwrap().is_empty());

        assert!(parse(&json!({"code": 401, "msg": "token expired", "success": false})).is_err());
        assert!(parse(&json!({"data": {}})).is_err());
        assert!(parse(&json!([1, 2])).is_err());
    }
}
