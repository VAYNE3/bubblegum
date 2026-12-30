//! What the translator on this computer needs explained: a small model mixes
//! up weekdays and takes everyday Persian idioms word for word.

/// Longest first, so that "شنبه" is never found inside another day.
const DAYS: [(&str, &str); 9] = [
    ("پسفردا", "the day after tomorrow"),
    ("پریروز", "the day before yesterday"),
    ("چهارشنبه", "Wednesday"),
    ("پنجشنبه", "Thursday"),
    ("یکشنبه", "Sunday"),
    ("سهشنبه", "Tuesday"),
    ("دوشنبه", "Monday"),
    ("شنبه", "Saturday"),
    ("جمعه", "Friday"),
];

/// Part of the words as people say them, and what they mean.
const IDIOMS: [(&str, &str); 80] = [
    ("دستت طلا", "thank you so much"),
    ("زحمت کشید", "thanks for going to all that trouble"),
    ("زحمتت", "sorry to bother you, or thanks for the trouble"),
    ("جبران می‌کنم", "I owe you one"),
    ("راه بیا", "to give the speaker a better price"),
    ("جات خالی", "wish you'd been there"),
    ("جاتون خالی", "wish you'd been there"),
    ("با بچه‌ها", "with friends (not children)"),
    ("دستم بنده", "I'm in the middle of something"),
    ("رو مخ", "gets on someone's nerves"),
    ("سرت سلامت", "it's okay, these things happen"),
    ("دستم خالی", "money's tight"),
    ("شیرینیش کو", "a joke: so when are you treating us?"),
    ("می‌پره", "will walk away, will be gone"),
    ("چشمم آب نمی‌خور", "I doubt it, I don't have high hopes"),
    ("کم پیدا", "haven't seen you in ages"),
    ("تو رو خدا", "please, I'm begging you"),
    ("چه خبر", "what's up, how are things"),
    ("ردیف", "all good, sorted"),
    ("این داستانا", "and all that"),
    ("مبارک", "congratulations"),
    ("به سلامتی", "congrats, good for you"),
    ("خیالت راحت", "don't worry about it"),
    ("دست به سر", "to brush someone off"),
    ("از دستم در رفت", "it slipped my mind, or I lost my temper"),
    ("حواسم نبود", "I wasn't paying attention, my bad"),
    ("کلافه", "fed up, frustrated"),
    ("به هم ریخت", "messed up, or upset"),
    ("ته دلم", "deep down"),
    ("دلم می‌خواد", "I'd love to, I feel like"),
    ("دلم نمی‌خواد", "I don't want to"),
    ("بزنیم بیرون", "let's head out"),
    ("تو ذوق", "looks off, is a letdown"),
    ("چی به چیه", "what's what, how it works"),
    ("آخرش", "in the end"),
    ("برگردون", "give back, or pay back if it is money"),
    ("ایشالا", "hopefully"),
    ("ان‌شاءالله", "hopefully"),
    ("دورت بگرد", "a loving \"you're so sweet\""),
    ("جیگر", "a loving \"sweetie\""),
    ("دمت گرم", "thanks a lot, you're the best"),
    ("دمتون گرم", "thanks a lot, you're the best"),
    ("دمش گرم", "good for them, they're the best"),
    ("خسته نباشی", "a polite hello or \"good work\", nobody is tired"),
    ("قربونت", "a warm \"thanks\" or \"bye\""),
    ("قربانت", "a warm \"thanks\" or \"bye\""),
    ("فدات", "a warm \"thanks\" or \"no problem\""),
    ("دستت درد نکنه", "thank you"),
    ("دستتون درد نکنه", "thank you"),
    ("نوکرتم", "a playful \"thanks\""),
    ("چاکرتم", "a playful \"thanks\""),
    ("مخلصتم", "a playful \"thanks\""),
    ("شرمنده", "sorry"),
    ("قابلی نداره", "it's nothing, don't mention it"),
    ("قابل نداره", "it's nothing, don't mention it"),
    ("حال داد", "it was a lot of fun"),
    ("حال می‌ده", "it's a lot of fun"),
    ("پیچوند", "ditched, stood someone up"),
    ("می‌پیچون", "to ditch, to stand someone up"),
    ("ضایع", "embarrassing, lame"),
    ("سر رفته", "bored (about someone's mood)"),
    ("حوصله ندار", "not in the mood"),
    ("پایه‌ای", "are you down, are you in"),
    ("پایه‌ام", "I'm down, I'm in"),
    ("پایه‌م", "I'm down, I'm in"),
    ("سر به سر", "to tease"),
    ("سر کار گذاشت", "was messing with someone, pranked"),
    ("به خدا", "I swear, seriously"),
    ("مردم از", "\"I'm dying of\", the speaker talks about themselves, not about people"),
    ("سر پام", "I've been on my feet"),
    ("گیر داد", "keeps nagging, won't let it go"),
    ("گیر کرد", "got stuck"),
    ("بی‌خیال", "never mind, forget it"),
    ("سوتی", "an embarrassing slip"),
    ("ترکوند", "killed it, did great"),
    ("خفن", "awesome"),
    ("دلم برات تنگ", "I miss you"),
    ("سرم شلوغ", "I've been busy"),
    ("نمی‌ارزه", "it's not worth it"),
    ("جمع و جور", "tidy, compact"),
];

const JOINER: char = '\u{200C}';

/// Weekdays in English. Everything else stays as it was said.
pub fn with_english_days(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_word = i == 0 || !chars[i - 1].is_alphabetic() && chars[i - 1] != JOINER;
        let found = starts_word
            .then(|| DAYS.iter().find_map(|(day, english)| Some((day_at(&chars[i..], day)?, english))))
            .flatten();
        if let Some((length, english)) = found {
            out.push_str(english);
            i += length;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// How many characters `day` takes at the start of `chars`, written together,
/// with a space or with a joiner ("سه شنبه", "سه‌شنبه").
fn day_at(chars: &[char], day: &str) -> Option<usize> {
    let mut at = 0;
    for (n, letter) in day.chars().enumerate() {
        if n > 0 && matches!(chars.get(at), Some(&(' ' | JOINER))) {
            // Only the number before "شنبه" may stand apart. "پس فردا" with a
            // space can also be "so, tomorrow".
            let rest = &day[day.char_indices().nth(n).map_or(0, |(at, _)| at)..];
            let joined = rest == "فردا" && chars[at] == JOINER;
            if rest != "شنبه" && !joined {
                return None;
            }
            at += 1;
        }
        if chars.get(at) != Some(&letter) {
            return None;
        }
        at += 1;
    }
    let ends = chars.get(at).is_none_or(|c| !c.is_alphabetic());
    ends.then_some(at)
}

/// The idioms in `text` with their meaning, for the translator to read.
pub fn notes(text: &str) -> String {
    let plain = |s: &str| s.replace(JOINER, " ");
    let text = plain(text);
    let mut notes = String::new();
    for (said, means) in IDIOMS {
        if text.contains(&plain(said)) {
            notes.push_str(&format!(" Here \"{said}\" means: {means}."));
        }
    }
    notes
}

/// `text` without the "well, look" it opens with: said out loud it buys time,
/// in English nobody types it.
pub fn without_opening(text: &str) -> &str {
    let mut rest = text.trim();
    loop {
        let next = ["خب ", "خب،", "خوب ببین", "ببین،", "ببین ببین", "یعنی،"]
            .iter()
            .find_map(|filler| rest.strip_prefix(filler));
        match next {
            Some(after) if after.chars().filter(|c| c.is_alphabetic()).count() > 3 => {
                rest = after.trim_start_matches([' ', '،', ',']);
            }
            _ => return rest,
        }
    }
}

/// `text` in pieces a small model gets through without losing anything, cut
/// after sentences.
pub fn pieces(text: &str) -> Vec<&str> {
    const ENOUGH: usize = 350;
    let mut out = Vec::new();
    let (mut start, mut length) = (0, 0);
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        length += 1;
        let next_is_space = chars.peek().is_some_and(|(_, c)| c.is_whitespace());
        let sentence = matches!(c, '.' | '؟' | '?' | '!' | '\n');
        // Someone who never stops: any comma or, in the end, any space.
        let comma = matches!(c, '،' | ',') && length >= 2 * ENOUGH;
        let space = c.is_whitespace() && length >= 3 * ENOUGH;
        if length >= ENOUGH && (sentence && next_is_space || c == '\n' || comma) || space {
            let end = at + c.len_utf8();
            out.push(text[start..end].trim());
            (start, length) = (end, 0);
        }
    }
    out.push(text[start..].trim());
    out.retain(|piece| !piece.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_however_it_is_written() {
        assert_eq!(with_english_days("چهارشنبه ساعت نه"), "Wednesday ساعت نه");
        assert_eq!(with_english_days("تا سه‌شنبه یا سه شنبه"), "تا Tuesday یا Tuesday");
        assert_eq!(with_english_days("پنج‌شنبه، شنبه."), "Thursday، Saturday.");
        assert_eq!(with_english_days("یکشنبه و دوشنبه و جمعه"), "Sunday و Monday و Friday");
        for same in ["شنبه‌ها", "جمعیت", "پنج تا", "سه نفر"] {
            let out = with_english_days(same);
            assert!(out == same || out == "Saturday\u{200C}ها", "{out}");
        }
    }

    #[test]
    fn the_day_after_tomorrow_is_not_tomorrow() {
        assert_eq!(with_english_days("واسه پس‌فردا، چون فردا"), "واسه the day after tomorrow، چون فردا");
        assert_eq!(with_english_days("پس فردا میام"), "پس فردا میام");
        assert_eq!(with_english_days("پریروز بود"), "the day before yesterday بود");
    }

    #[test]
    fn an_opening_filler_goes_and_the_rest_stays() {
        assert_eq!(without_opening("خب ببین، فردا میام"), "فردا میام");
        assert_eq!(without_opening("ببین اوکیه یا نه"), "ببین اوکیه یا نه");
        assert_eq!(without_opening("خب."), "خب.");
        assert_eq!(without_opening("خب باشه"), "خب باشه".strip_prefix("خب ").unwrap());
    }

    #[test]
    fn idioms_are_explained_with_or_without_a_joiner() {
        assert!(notes("پایه‌ای بریم؟").contains("are you down"));
        assert!(notes("پایه ای بریم؟").contains("are you down"));
        assert_eq!(notes("فردا میام."), "");
    }

    #[test]
    fn long_texts_are_cut_after_sentences_and_nothing_is_lost() {
        let sentence = "این یک جمله است که چند کلمه دارد. ";
        let text = sentence.repeat(40);
        let pieces = pieces(&text);
        assert!(pieces.len() > 2);
        assert!(pieces.iter().all(|p| p.ends_with('.') && p.chars().count() < 450));
        assert_eq!(pieces.join(" "), text.trim());
        assert_eq!(super::pieces("سلام"), ["سلام"]);
        assert!(super::pieces(&"کلمه ".repeat(600)).len() > 1);
    }
}
