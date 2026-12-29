//! A note as text: for the clipboard, a file, a language model or MCP.

use super::store::{Note, Segment};
use chrono::{Local, TimeZone};

/// `1:02:09`, or `2:09` in the first hour.
pub fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1_000;
    match s / 3_600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

pub fn date(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// One line per turn: a speaker's segments run together until the other
/// speaks, or a minute is full.
pub fn transcript(segments: &[Segment]) -> String {
    const TURN_MS: i64 = 60_000;
    let mut out = String::new();
    let mut turn: Option<(&Segment, i64)> = None;
    for segment in segments {
        match turn {
            Some((first, start))
                if first.speaker == segment.speaker && segment.start_ms - start < TURN_MS =>
            {
                out.push(' ');
            }
            _ => {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!(
                    "[{}] {}: ",
                    clock(segment.start_ms),
                    segment.speaker.label()
                ));
                turn = Some((segment, segment.start_ms));
            }
        }
        out.push_str(segment.text.trim());
    }
    out
}

pub fn note(note: &Note, segments: &[Segment]) -> String {
    let title = match note.title.trim() {
        "" => "Untitled note",
        title => title,
    };
    let mut out = format!("# {title}\n\n{}", date(note.created_at));
    if note.duration_ms > 0 {
        out.push_str(&format!(" · {}", clock(note.duration_ms)));
    }
    for (heading, text) in [
        ("Summary", note.summary.as_str()),
        ("My notes", note.body.as_str()),
        ("Transcript", &transcript(segments)),
    ] {
        if !text.trim().is_empty() {
            out.push_str(&format!("\n\n## {heading}\n\n{}", text.trim()));
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::super::store::Speaker;
    use super::*;

    #[test]
    fn turns_run_together_until_someone_else_speaks() {
        let segment = |speaker, start_ms, text: &str| Segment {
            id: 0,
            note_id: 0,
            speaker,
            start_ms,
            end_ms: start_ms + 1_000,
            text: text.into(),
        };
        let text = transcript(&[
            segment(Speaker::Me, 0, "Hi."),
            segment(Speaker::Me, 2_000, "Ready?"),
            segment(Speaker::Others, 4_000, "Yes."),
            segment(Speaker::Others, 3_730_000, "Bye."),
        ]);
        assert_eq!(
            text,
            "[0:00] Me: Hi. Ready?\n[0:04] Others: Yes.\n[1:02:10] Others: Bye."
        );
    }
}
