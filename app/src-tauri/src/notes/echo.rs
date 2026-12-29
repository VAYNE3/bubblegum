//! Without headphones the microphone also hears the others from the
//! speakers. Such speech was already written down from the computer's own
//! sound, so the microphone's copy of it is dropped.

use super::store::{Segment, Speaker};
use crate::flow::plain;

/// Sound takes a moment to come back, and the two are cut apart separately.
const SLACK_MS: i64 = 1_500;
/// Two hearings of one word are rarely spelled just the same.
const SAME_WORD: f64 = 0.72;
/// This much of what the microphone heard has to be in the others' words.
const ECHO_SHARE: f64 = 0.65;

fn words(text: &str) -> Vec<String> {
    plain(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn overlaps(a: &Segment, b: &Segment) -> bool {
    a.start_ms < b.end_ms + SLACK_MS && b.start_ms < a.end_ms + SLACK_MS
}

/// Whether `mine` only repeats what the others said around then.
pub fn is_echo(mine: &Segment, recent: &[Segment]) -> bool {
    let theirs: Vec<String> = recent
        .iter()
        .filter(|s| s.speaker == Speaker::Others && overlaps(mine, s))
        .flat_map(|s| words(&s.text))
        .collect();
    let mine = words(&mine.text);
    if mine.is_empty() || theirs.is_empty() {
        return false;
    }
    let heard = mine
        .iter()
        .filter(|w| {
            theirs
                .iter()
                .any(|t| strsim::normalized_levenshtein(w, t) >= SAME_WORD)
        })
        .count();
    // "Yes" said back to a "yes" is an answer; it takes more to be sure.
    let needed = if mine.len() < 3 { 1.0 } else { ECHO_SHARE };
    mine.len() > 1 && heard as f64 / mine.len() as f64 >= needed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(speaker: Speaker, at: i64, text: &str) -> Segment {
        Segment {
            id: at,
            note_id: 1,
            speaker,
            start_ms: at,
            end_ms: at + 3_000,
            text: text.into(),
        }
    }

    #[test]
    fn drops_the_speakers_coming_back() {
        let others = [segment(
            Speaker::Others,
            1_000,
            "So the plan is to launch the new site on Thursday morning.",
        )];
        let echo = segment(Speaker::Me, 1_400, "the plan is to lunch the new sight on Thursday");
        assert!(is_echo(&echo, &others));
        let late = segment(Speaker::Me, 60_000, "the plan is to launch the new site");
        assert!(!is_echo(&late, &others));
    }

    #[test]
    fn keeps_answers() {
        let others = [segment(Speaker::Others, 0, "فردا ساعت سه جلسه داریم، میای؟")];
        assert!(!is_echo(&segment(Speaker::Me, 500, "آره حتماً میام، فایل رو هم میارم"), &others));
        let yes = [segment(Speaker::Others, 0, "Yes.")];
        assert!(!is_echo(&segment(Speaker::Me, 500, "Yes."), &yes));
    }
}
