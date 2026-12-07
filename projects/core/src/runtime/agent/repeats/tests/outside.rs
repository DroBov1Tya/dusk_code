//! Steps that only reach beyond the project get a note at the mark and again a mark
//! later; a step that works in the project starts the count over.

use dusk_protocol::thread::RepeatRung;
use serde_json::json;

use super::super::{Facts, Repeats, outside::NOTE_AT};
use crate::{config::Limits, providers::ToolCall, tools::ToolResult};

/// Runs one call as its own step, each with a new result as a screenshot would give;
/// the rung and count of its notice.
fn step(repeats: &mut Repeats, number: u32, outside: bool) -> Option<(RepeatRung, u32)> {
    repeats.step("t");
    let call = ToolCall {
        id: "call".into(),
        name: if outside { "screenshot" } else { "read_file" }.into(),
        arguments: json!({ "n": number }),
    };
    let result = ToolResult::text(format!("picture {number}"));
    let facts = Facts {
        read_only: true,
        writes_project: false,
        outside,
        ..Facts::default()
    };
    repeats
        .note(
            "t",
            &call,
            &result,
            &result.content,
            &facts,
            &Limits::default(),
        )
        .map(|notice| (notice.rung, notice.count))
}

#[test]
fn a_run_outside_the_project_is_asked_about_at_each_mark() {
    let mut repeats = Repeats::default();
    let notes: Vec<_> = (0..=2 * NOTE_AT)
        .filter_map(|number| step(&mut repeats, number, true))
        .collect();
    assert_eq!(
        notes,
        [
            (RepeatRung::OffProject, NOTE_AT),
            (RepeatRung::OffProject, 2 * NOTE_AT)
        ]
    );
}

#[test]
fn a_step_in_the_project_starts_the_count_over() {
    let mut repeats = Repeats::default();
    for number in 0..NOTE_AT - 1 {
        assert_eq!(step(&mut repeats, number, true), None);
    }
    assert_eq!(step(&mut repeats, 100, false), None);
    for number in 0..NOTE_AT {
        assert_eq!(step(&mut repeats, 200 + number, true), None);
    }
    assert_eq!(
        step(&mut repeats, 300, true),
        Some((RepeatRung::OffProject, NOTE_AT))
    );
}
