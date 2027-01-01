// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The particles of Korean (docs/adr/0158, D4): which of its two forms a particle takes after a word,
//! by the sound the word ends in.

use crate::plan::Pair;

/// What a word ends in, as far as a particle asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Final {
    /// No final consonant.
    Open,
    /// The consonant rieul.
    Rieul,
    /// Any other consonant.
    Closed,
}

impl Pair {
    /// The form after a final consonant and the form after none.
    const fn forms(self) -> (&'static str, &'static str) {
        match self {
            Pair::Topic => ("은", "는"),
            Pair::Subject => ("이", "가"),
            Pair::Object => ("을", "를"),
            Pair::With => ("과", "와"),
            Pair::Toward => ("으로", "로"),
        }
    }
}

/// Writes after `text` the form of `pair` its final sound takes, or both where the sound is not
/// known.
pub(crate) fn attach(text: &mut String, pair: Pair) {
    let (closed, open) = pair.forms();
    match final_of(text) {
        Some(Final::Open) => text.push_str(open),
        Some(Final::Rieul) if pair == Pair::Toward => text.push_str(open),
        Some(Final::Rieul | Final::Closed) => text.push_str(closed),
        None => {
            text.push_str(closed);
            text.push('(');
            text.push_str(open);
            text.push(')');
        }
    }
}

/// The final sound of `text`, where its last characters say how it is read.
fn final_of(text: &str) -> Option<Final> {
    match text.chars().next_back()? {
        // The final consonant of a syllable is the last factor of its number (The Unicode Standard,
        // section 3.12, "Conjoining Jamo Behavior"); the eighth is rieul.
        syllable @ '가'..='힣' => Some(match (u32::from(syllable) - u32::from('가')) % 28 {
            0 => Final::Open,
            8 => Final::Rieul,
            _ => Final::Closed,
        }),
        '0'..='9' => final_of_number(text),
        _ => None,
    }
}

/// The final sound of the number `text` ends in, a digit last, by its reading in Sino-Korean
/// numerals.
fn final_of_number(text: &str) -> Option<Final> {
    let bytes = text.as_bytes();
    let run = |end: usize| {
        let digits = bytes[..end]
            .iter()
            .rev()
            .take_while(|byte| byte.is_ascii_digit());
        end - digits.count()
    };
    let digit_before = |at: usize| at > 1 && bytes[at - 2].is_ascii_digit();
    let first = run(bytes.len());
    match first.checked_sub(1).map(|before| bytes[before]) {
        // The digits after the decimal separator are read one by one.
        Some(b'.') if digit_before(first) => {
            return Some(final_of_digit(bytes[bytes.len() - 1]));
        }
        // A clock's minutes or seconds, whose unit is read and not written.
        Some(b':') if digit_before(first) => return None,
        _ => {}
    }
    // The whole digits, last first, the groups of three joined over their separators.
    let mut digits: Vec<u8> = bytes[first..].iter().rev().copied().collect();
    let mut group = first;
    let mut length = digits.len();
    while length == 3 && group > 0 && bytes[group - 1] == b',' && digit_before(group) {
        let next = run(group - 1);
        digits.extend(bytes[next..group - 1].iter().rev());
        length = group - 1 - next;
        group = next;
    }
    let Some(place) = digits.iter().position(|digit| *digit != b'0') else {
        return Some(final_of_digit(b'0'));
    };
    Some(match place {
        0 => final_of_digit(digits[0]),
        // Sip, baek and cheon.
        1..=3 => Final::Closed,
        // The unit of a group of four digits: man, eok, jo, gyeong, hae, ja, yang, gu, gan, jeong.
        _ => match place / 4 {
            3 | 5 | 6 | 8 => Final::Open,
            1..=10 => Final::Closed,
            _ => return None,
        },
    })
}

fn final_of_digit(digit: u8) -> Final {
    match digit {
        // I, sa, o and gu.
        b'2' | b'4' | b'5' | b'9' => Final::Open,
        // Il, chil and pal.
        b'1' | b'7' | b'8' => Final::Rieul,
        // Yeong, sam and yuk.
        _ => Final::Closed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_read_by_what_it_ends_in() {
        use Final::{Closed, Open, Rieul};
        for (text, held) in [
            ("사과", Some(Open)),
            ("수박", Some(Closed)),
            ("서울", Some(Rieul)),
            ("힣", Some(Closed)),
            ("가", Some(Open)),
            ("0", Some(Closed)),
            ("1", Some(Rieul)),
            ("2", Some(Open)),
            ("3", Some(Closed)),
            ("4", Some(Open)),
            ("5", Some(Open)),
            ("6", Some(Closed)),
            ("7", Some(Rieul)),
            ("8", Some(Rieul)),
            ("9", Some(Open)),
            ("10", Some(Closed)),
            ("12", Some(Open)),
            ("20", Some(Closed)),
            ("100", Some(Closed)),
            ("105", Some(Open)),
            ("1,000", Some(Closed)),
            ("20,000", Some(Closed)),
            ("1,000,000", Some(Closed)),
            ("100,000,000", Some(Closed)),
            ("1,000,000,000,000", Some(Open)),
            ("1000000000000", Some(Open)),
            ("10,000,000,000,000,000", Some(Closed)),
            ("100,000,000,000,000,000,000", Some(Open)),
            ("3.5", Some(Open)),
            ("2.0", Some(Closed)),
            ("1,000.1", Some(Rieul)),
            ("007", Some(Rieul)),
            ("000", Some(Closed)),
            // No group of a number: the digits after the comma are a number of their own.
            ("3,0000", Some(Closed)),
            (",000", Some(Closed)),
            (".5", Some(Open)),
            ("오후 3:05", None),
            ("50%", None),
            ("SCE", None),
            ("수박)", None),
            ("", None),
        ] {
            assert_eq!(final_of(text), held, "{text}");
        }
        // The units past the last one a decimal of 38 digits reaches have no reading here.
        let jeong = format!("1{}", "0".repeat(40));
        assert_eq!(final_of(&jeong), Some(Closed));
        assert_eq!(final_of(&format!("{jeong}0000")), None);
    }

    #[test]
    fn a_particle_takes_the_form_of_the_sound_before_it() {
        for (word, pair, written) in [
            ("사과", Pair::Topic, "사과는"),
            ("수박", Pair::Topic, "수박은"),
            ("사과", Pair::Subject, "사과가"),
            ("수박", Pair::Subject, "수박이"),
            ("사과", Pair::Object, "사과를"),
            ("수박", Pair::Object, "수박을"),
            ("사과", Pair::With, "사과와"),
            ("수박", Pair::With, "수박과"),
            ("학교", Pair::Toward, "학교로"),
            ("집", Pair::Toward, "집으로"),
            ("서울", Pair::Toward, "서울로"),
            ("서울", Pair::Object, "서울을"),
            ("SCE", Pair::Topic, "SCE은(는)"),
            ("SCE", Pair::Toward, "SCE으로(로)"),
        ] {
            let mut text = word.to_string();
            attach(&mut text, pair);
            assert_eq!(text, written);
        }
    }
}
