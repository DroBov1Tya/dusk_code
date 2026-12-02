//! A unified diff as the ledger keeps it, read back into hunks: one reader for every
//! client that draws what a step changed in a file.

use super::{DiffKind, DiffLine, Hunk};

/// The hunks of a unified diff without file headers. Lines that belong to no hunk are
/// skipped: `\ No newline`, and the note the core ends a cut diff with.
pub fn unified_hunks(diff: &str) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    let (mut old, mut new) = (0u32, 0u32);
    for line in diff.lines() {
        if let Some(range) = line.strip_prefix("@@ ") {
            let start = |mark: char| {
                range
                    .split_whitespace()
                    .find_map(|part| part.strip_prefix(mark))
                    .and_then(|part| part.split(',').next())
                    .and_then(|number| number.parse::<u32>().ok())
                    .unwrap_or(1)
            };
            (old, new) = (start('-'), start('+'));
            hunks.push(Hunk {
                header: line.to_owned(),
                lines: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = hunks.last_mut() else {
            continue;
        };
        let (kind, text) = match line.chars().next() {
            Some('+') => (DiffKind::Added, &line[1..]),
            Some('-') => (DiffKind::Removed, &line[1..]),
            Some(' ') => (DiffKind::Context, &line[1..]),
            None => (DiffKind::Context, ""),
            _ => continue,
        };
        hunk.lines.push(DiffLine {
            kind,
            old: (kind != DiffKind::Added).then_some(old),
            new: (kind != DiffKind::Removed).then_some(new),
            text: text.to_owned(),
        });
        match kind {
            DiffKind::Context => (old, new) = (old + 1, new + 1),
            DiffKind::Added => new += 1,
            DiffKind::Removed => old += 1,
        }
    }
    hunks
}

/// The lines a unified diff adds and removes.
pub fn unified_counts(diff: &str) -> (u64, u64) {
    unified_hunks(diff)
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .fold((0, 0), |(added, removed), line| match line.kind {
            DiffKind::Added => (added + 1, removed),
            DiffKind::Removed => (added, removed + 1),
            DiffKind::Context => (added, removed),
        })
}

/// Where a removed line and the added line that replaced it differ, as the byte range
/// of each that is its own: what they share at the start and the end is left out.
/// `None` when they share too little to be one line rewritten.
pub fn rewritten(old: &str, new: &str) -> Option<((usize, usize), (usize, usize))> {
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .take_while(|((_, a), b)| a == b)
        .last()
        .map_or(0, |((at, a), _)| at + a.len_utf8());
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let shared = prefix + suffix;
    let shorter = old.len().min(new.len());
    (shorter > 0 && shared * 2 >= shorter && shared < old.len().max(new.len()))
        .then_some(((prefix, old.len() - suffix), (prefix, new.len() - suffix)))
}

/// For each line of a hunk, the part of it to mark as rewritten: a run of removed lines
/// followed by as many added ones is the same lines changed, paired in order.
pub fn rewritten_parts(lines: &[DiffLine]) -> Vec<Option<(usize, usize)>> {
    let mut parts = vec![None; lines.len()];
    let mut at = 0;
    while at < lines.len() {
        let run = |from: usize, kind: DiffKind| {
            lines[from..]
                .iter()
                .take_while(|line| line.kind == kind)
                .count()
        };
        let removed = run(at, DiffKind::Removed);
        let added = run(at + removed, DiffKind::Added);
        if removed > 0 && removed == added {
            for pair in 0..removed {
                let (old, new) = (at + pair, at + removed + pair);
                if let Some((own_old, own_new)) = rewritten(&lines[old].text, &lines[new].text) {
                    parts[old] = Some(own_old);
                    parts[new] = Some(own_new);
                }
            }
        }
        at += (removed + added).max(1);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unified_diff_reads_back_with_line_numbers_and_pairs() {
        let diff = "@@ -3,3 +3,3 @@\n a\n-let x = 1;\n+let x = 2;\n b\n[diff cut: 2 more lines]\n";
        let hunks = unified_hunks(diff);
        assert_eq!(hunks.len(), 1);
        let lines = &hunks[0].lines;
        assert_eq!(lines.len(), 4);
        assert_eq!((lines[1].old, lines[1].new), (Some(4), None));
        assert_eq!((lines[2].old, lines[2].new), (None, Some(4)));
        assert_eq!((lines[3].old, lines[3].new), (Some(5), Some(5)));
        assert_eq!(unified_counts(diff), (1, 1));
        let parts = rewritten_parts(lines);
        assert_eq!(parts, [None, Some((8, 9)), Some((8, 9)), None]);
    }
}
