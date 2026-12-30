//! The translator says it right but keeps the shape of the Persian sentence.
//! Apple's own model, on Macs that have it, says the same thing again the way
//! an English speaker would have. It costs about half a second and no
//! download. Elsewhere the translation stays as it is.

use super::{prompt, TranslateStyle};
use std::collections::BTreeSet;

const RULES: &str = "You rewrite English messages that were translated from another language too \
literally. Write what a native American English speaker would have typed themselves to make the \
same point in the same situation.\n\
Start from the point, not from the sentence: reorder, merge, and drop fillers like \"look\", \
\"listen\", \"I wanted to say\", \"the thing is\". Swap foreign phrasing for the everyday English \
expression.\n\
Keep every fact: names, numbers, days, times, money, reasons, and whether it is a question. Keep \
who does what to whom, and call people what the message calls them (the client stays the client). \
A sentence that already sounds natural stays as it is. Add nothing. Never answer the message. No \
dashes.";

const DRAFTS: [&str; 3] = [
    "Look, I wanted to tell you that if you can come a little earlier it would be very good, \
because after that I have to go somewhere.",
    "What I am saying is that this color is not good, a person looks at it and their eyes get \
bothered.",
    "I did not find time today to do that work, I will do it tomorrow morning for sure.",
];

fn style(style: TranslateStyle) -> (&'static str, [&'static str; 3]) {
    match style {
        TranslateStyle::GenZ => (
            "Gen Z texting a close friend: lowercase, short, with one or two bits of real slang \
(ngl, fr, lowkey, tbh, bro), never more, and only where a real person would put it.",
            [
                "any chance you can pull up a lil earlier? gotta be somewhere after",
                "ngl that color kinda hurts to look at",
                "didn't get to it today, i got you tomorrow morning fr",
            ],
        ),
        TranslateStyle::Casual => (
            "a relaxed text to a friend, with contractions.",
            [
                "Any chance you could come a little earlier? I've gotta be somewhere after.",
                "That color's kinda hard on the eyes.",
                "Didn't get to it today, but I'll have it done tomorrow morning for sure.",
            ],
        ),
        TranslateStyle::Friendly => (
            "a warm, kind message to someone the writer likes but doesn't know well, with \
contractions and no slang.",
            [
                "Would you mind coming a little earlier? I have to be somewhere right after!",
                "I'm not sure about that color, it's a little hard on the eyes.",
                "Sorry, I didn't get to it today, but I'll definitely do it tomorrow morning!",
            ],
        ),
        TranslateStyle::Professional => (
            "a polite, plain message to a colleague, with contractions and no slang.",
            [
                "Would you be able to come a bit earlier? I have somewhere to be afterwards.",
                "I don't think this color works. It's a little hard on the eyes.",
                "I didn't get to this today, but I'll have it done tomorrow morning.",
            ],
        ),
        TranslateStyle::Direct => (
            "as short as it gets while keeping every fact, plain and polite.",
            [
                "Can you come a bit earlier? I have to be somewhere after.",
                "That color is hard on the eyes.",
                "Didn't get to it today. I'll do it tomorrow morning.",
            ],
        ),
    }
}

fn instructions(chosen: TranslateStyle) -> String {
    let (how, rewritten) = style(chosen);
    let mut out = format!("{RULES}\nStyle: {how}");
    for (draft, rewritten) in DRAFTS.iter().zip(rewritten) {
        out.push_str(&format!("\nMessage: {draft}\nRewritten: {rewritten}"));
    }
    out
}

/// `draft` as a native speaker would put it. `None`: keep the draft, because
/// this computer can't do it or a fact went missing.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub async fn polish(style: TranslateStyle, draft: &str) -> Option<String> {
    use crate::apple_intelligence as apple;
    use log::debug;
    use std::time::Duration;

    const PATIENCE: Duration = Duration::from_secs(8);
    if !apple::check_apple_intelligence_availability() {
        return None;
    }
    let (rules, message) = (instructions(style), format!("Message: {draft}\nRewritten:"));
    let work = tokio::task::spawn_blocking(move || {
        apple::process_text_with_system_prompt(&rules, &message, 0, apple::Shape::Reworded)
    });
    let answer = match tokio::time::timeout(PATIENCE, work).await {
        Ok(Ok(Ok(answer))) => answer,
        Ok(Ok(Err(e))) => {
            debug!("Rewording failed: {e}");
            return None;
        }
        _ => {
            debug!("Rewording took too long");
            return None;
        }
    };
    let answer = prompt::tidy(answer.trim().trim_start_matches("Rewritten:"));
    let kept = same_facts(draft, &answer);
    if !kept {
        debug!("The reworded text lost something, so the first one stays");
    }
    kept.then_some(answer)
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub async fn polish(_: TranslateStyle, _: &str) -> Option<String> {
    None
}

const NUMBERS: [&str; 20] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    "twenty",
];

/// Said wrong, these send people to the wrong place or on the wrong day.
const EXACT: [&str; 27] = [
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today",
    "tomorrow", "yesterday", "tonight", "night", "morning", "noon", "afternoon", "evening", "week",
    "month", "year", "hundred", "thousand", "million", "billion", "half", "hour", "hours",
    "minutes",
];

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '.' | ',' | ':'))
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
}

/// Numbers, days and times, however they are written.
fn facts(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for word in words(text) {
        let word = word.to_lowercase();
        let word = word.strip_suffix("'s").unwrap_or(&word);
        let word = match word {
            "tmrw" => "tomorrow",
            other => other,
        };
        if word.contains(|c: char| c.is_ascii_digit()) {
            let digits = word.trim_end_matches(|c: char| c.is_alphabetic());
            out.insert(digits.replace(',', "").trim_end_matches(":00").to_string());
        } else if let Some(n) = NUMBERS.iter().position(|number| *number == word) {
            // "one" is mostly no number: "that one", "one of them".
            if n > 0 {
                out.insert((n + 1).to_string());
            }
        } else if EXACT.contains(&word) {
            out.insert(word.to_string());
        }
    }
    out
}

/// Words with a capital inside a sentence.
fn names(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut starts = true;
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let bare = bare.strip_suffix("'s").unwrap_or(bare);
        let capital = bare.chars().next().is_some_and(char::is_uppercase);
        let pronoun = bare == "I" || bare.starts_with("I'");
        if capital && !starts && !pronoun {
            out.insert(bare.to_lowercase());
        }
        starts = word.ends_with(['.', '!', '?', ':']);
    }
    out
}

fn says_no(text: &str) -> bool {
    // These only soften a sentence.
    let text = text
        .to_lowercase()
        .replace("don't know", "")
        .replace("not sure", "")
        .replace("don't worry", "");
    let no = words(&text).any(|word| {
        word.ends_with("n't")
            || matches!(
                word,
                "no" | "not" | "never" | "nothing" | "nobody" | "none" | "cannot" | "without"
                    | "nah" | "can't" | "dont" | "cant" | "wont" | "didnt"
            )
    });
    no
}

/// "It would be good if you could" turns into "Could you?". A question never
/// turns into something else.
fn still_asks(draft: &str, answer: &str) -> bool {
    let polite = words(draft).any(|word| {
        matches!(word.to_lowercase().as_str(), "if" | "could" | "would" | "please" | "maybe" | "let's")
    });
    match (draft.contains('?'), answer.contains('?')) {
        (true, asks) => asks,
        (false, true) => polite,
        (false, false) => true,
    }
}

/// "I sent it" must not turn into "You sent it", nor him into her.
fn same_people(draft: &str, answer: &str) -> bool {
    let about_you = |text: &str| {
        text.split(['.', '!', '?', ',', '\n']).any(|part| {
            let first = words(part).next().unwrap_or_default().to_lowercase();
            matches!(first.split('\'').next(), Some("you" | "your"))
        })
    };
    let has = |text: &str, some: &[&str]| words(text).any(|w| some.contains(&w.to_lowercase().as_str()));
    let same = |some: &[&str]| has(draft, some) == has(answer, some);
    (about_you(draft) || !about_you(answer))
        && same(&["he", "him", "his", "he's", "he'll"])
        && same(&["she", "her", "hers", "she's", "she'll"])
}

/// Orders a model may carry out instead of passing on.
const ORDERS: [&str; 12] = [
    "write", "tell", "explain", "translate", "summarize", "list", "describe", "calculate",
    "compose", "create", "answer", "rewrite",
];
/// People whose place "they" or "you" can't take.
const PEOPLE: [&str; 10] = [
    "client", "customer", "boss", "manager", "doctor", "teacher", "landlord", "lawyer", "team",
    "friend",
];

/// Every order and person in the draft is still there.
fn still_there(draft: &str, answer: &str) -> bool {
    let (draft, answer) = (draft.to_lowercase(), answer.to_lowercase().replace("let ", "tell "));
    let same = |text: &str| text.replace("customer", "client");
    let (draft, answer) = (same(&draft), same(&answer));
    let said: BTreeSet<&str> = words(&draft).collect();
    let stem = |word: &str| word.trim_end_matches('e').to_string();
    let sorry = |text: &str| text.contains("sorry") || text.contains("apolog") || text.contains("my bad");
    sorry(&draft) == sorry(&answer)
        && ORDERS.iter().filter(|order| said.contains(*order)).all(|order| answer.contains(&stem(order)))
        && PEOPLE.iter().filter(|who| draft.contains(*who)).all(|who| answer.contains(who))
}

fn same_facts(draft: &str, answer: &str) -> bool {
    let (before, after) = (words(draft).count(), words(answer).count());
    let lower: BTreeSet<String> = words(answer)
        .map(|word| word.to_lowercase())
        .map(|word| word.strip_suffix("'s").unwrap_or(&word).to_string())
        .collect();
    // A third of the words is the least a filler-heavy draft comes down to.
    let length = after > 0 && after * 3 >= before && after * 2 <= before * 3 + 8;
    length
        && facts(draft) == facts(answer)
        && names(draft).is_subset(&lower)
        && still_asks(draft, answer)
        && same_people(draft, answer)
        && still_there(draft, answer)
        && says_no(draft) == says_no(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reworded_text_with_the_same_facts_passes() {
        for (draft, answer) in [
            (
                "Look, what I'm saying is that if you can come at 5:00 on Friday, it would be good, okay?",
                "Any chance you could come Friday at five?",
            ),
            ("The price is 2,500,000 and it's not worth it.", "It's 2500000. Not worth it."),
            ("If we could do it on Monday, I don't know, it'd be good.", "Could we do it Monday?"),
            ("If it's late, the customer will leave.", "The client leaves if it's late."),
            ("I deployed it. Can you check?", "Deployed it. Can you check?"),
            ("Tell Sara that I will do it tomorrow.", "Let Sara know I'll do it tomorrow."),
        ] {
            assert!(same_facts(draft, answer), "{answer}");
        }
    }

    #[test]
    fn a_reworded_text_that_lost_or_changed_something_does_not() {
        for (draft, answer) in [
            ("Come on Friday at five.", "Come on Friday."),
            ("Come on Friday at five.", "Come on Thursday at five."),
            ("Let's do it the day after tomorrow.", "Let's do it soon."),
            ("Please tell Sara about it.", "Please tell her about it."),
            ("Can you send me the file?", "Send me the file."),
            ("I'm not going to the party with you.", "I'm going to the party with you."),
            ("What is the capital of France?", "Paris is the capital of France, isn't it?"),
            ("I'm tired.", ""),
            ("Yes, I deployed it. Can you check?", "You deployed it. Can you take a look?"),
            ("Call Sara. Tell him it's good.", "Call Sara and tell her it's good."),
            ("Sorry for the delay. I'll do it.", "I'll do it."),
            ("Write me a poem about spring.", "Spring brings the sun. Flowers open."),
            ("The customer will leave us.", "They will leave us."),
            ("The file is ready.", "Is the file ready?"),
        ] {
            assert!(!same_facts(draft, answer), "{answer}");
        }
    }

    #[test]
    fn the_examples_keep_the_facts_themselves() {
        use TranslateStyle::*;
        for chosen in [GenZ, Casual, Friendly, Professional, Direct] {
            for example in style(chosen).1 {
                assert_eq!(prompt::tidy(example), example);
            }
            assert!(instructions(chosen).contains(DRAFTS[2]));
        }
    }
}
