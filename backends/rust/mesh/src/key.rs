// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The key of a session of a keyed pool (deploy.yaml's `sessions.key_from`, docs/adr/0107, D3):
//! the one function every path that names a session by what it carries reads it with. A pool reads
//! the key of an envelope its server received and of an entry of a journal it follows
//! (docs/adr/0114, D4); a router reads the key of an envelope it sends over a store binding with
//! the receiving pool's `key_from` (docs/adr/0182, D2), so the session a send reaches is the one
//! the same envelope would reach over any other binding.

use alloc::string::{String, ToString};

use sce_rust_runtime::json::{self, Value};

use crate::generated::envelope::Envelope;
use crate::peers::{segment_key, KeyFrom};
use crate::router::payload_text;

/// The key `envelope` names in a pool keyed by `key_from` whose keys hold at most
/// `max_key_bytes`, `client` being the name of the machine it came from, or why it names none.
pub(crate) fn key_of(
    key_from: KeyFrom,
    max_key_bytes: u32,
    client: &str,
    envelope: &Envelope<'_>,
) -> Result<String, String> {
    match key_from {
        KeyFrom::Client => bounded(client.to_string(), max_key_bytes),
        KeyFrom::Field(field) => bounded(field_key(envelope, field)?, max_key_bytes),
        // docs/adr/0114, D4: the one session of the pool, whatever the envelope carries.
        KeyFrom::One => Ok(String::new()),
    }
}

/// The key the origin of a session spells as `segment` (docs/adr/0182, D4), when it is a key of
/// a pool keyed by `key_from` whose keys hold at most `max_key_bytes`, or why it is none: the
/// segment is not a key's one spelling, or the key is not one the pool keeps.
pub(crate) fn addressed(
    segment: &str,
    key_from: KeyFrom,
    max_key_bytes: u32,
) -> Result<String, String> {
    let key = segment_key(segment)
        .ok_or_else(|| alloc::format!("'{segment}' is not a key as an origin spells it"))?;
    match key_from {
        KeyFrom::One if key.is_empty() => Ok(key),
        KeyFrom::One => Err(alloc::format!(
            "the pool keeps one session, whose key is the empty key, and '{segment}' names another"
        )),
        KeyFrom::Client | KeyFrom::Field(_) => bounded(key, max_key_bytes),
    }
}

/// `key`, read from an envelope or a followed entry, or why it names no session of a pool whose
/// keys hold at most `max_key_bytes`: it is empty, or longer. The empty key is the one session's
/// of a pool that keeps one ([`KeyFrom::One`]), which no key read is taken for.
pub(crate) fn bounded(key: String, max_key_bytes: u32) -> Result<String, String> {
    if key.is_empty() {
        return Err("its key is empty".to_string());
    }
    let most = usize::try_from(max_key_bytes).unwrap_or(usize::MAX);
    if key.len() > most {
        return Err(alloc::format!(
            "its key is {} bytes, more than the {most} a key of this pool holds",
            key.len()
        ));
    }
    Ok(key)
}

/// The key the field `field` of `envelope`'s data holds: a text as it is, an
/// integer as its digits.
fn field_key(envelope: &Envelope<'_>, field: &str) -> Result<String, String> {
    let text = payload_text(envelope).map_err(|codec| {
        alloc::format!("its data is in the {codec} codec, which the pool does not read")
    })?;
    key_in(&text, field)
}

/// The key the field `field` of `text`, a JSON object, holds: a text as it is,
/// an integer as its digits. What an envelope's data and an entry of a followed
/// journal (docs/adr/0114, D4) are keyed by alike.
pub(crate) fn key_in(text: &str, field: &str) -> Result<String, String> {
    let data = json::parse(text).map_err(|error| alloc::format!("its data is {error}"))?;
    match data.member(field) {
        Some(Value::Text(text)) => Ok(text.clone()),
        Some(Value::Number(digits)) if is_integer(digits) => Ok(digits.clone()),
        Some(_) => Err(alloc::format!(
            "its field '{field}' is neither a text nor an integer"
        )),
        None => Err(alloc::format!("its data has no field '{field}'")),
    }
}

/// Whether a JSON number's spelling is an integer: digits, after a sign.
fn is_integer(digits: &str) -> bool {
    let unsigned = digits.strip_prefix('-').unwrap_or(digits);
    !unsigned.is_empty() && unsigned.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/adr/0182, D2 and D4: a key an origin names is read back as the pool keeps it, and one
    /// the pool cannot keep is refused. Red if `addressed` takes a second spelling, a key past the
    /// bound, or a named key for a pool of one.
    #[test]
    fn a_key_an_origin_names_is_one_the_receiving_pool_keeps() {
        let field = KeyFrom::Field("room");
        assert_eq!(addressed("room%201", field, 16).as_deref(), Ok("room 1"));
        assert_eq!(addressed("", KeyFrom::One, 0).as_deref(), Ok(""));
        assert!(
            addressed("room%2f1", field, 16).is_err(),
            "a second spelling"
        );
        assert!(
            addressed("", field, 16).is_err(),
            "the empty key of a keyed pool"
        );
        assert!(
            addressed("a-long-room-name", field, 4).is_err(),
            "past the bound"
        );
        assert!(addressed("r1", KeyFrom::One, 0).is_err(), "a pool of one");
    }

    /// docs/adr/0107, D3: a field's key is a text as it is or an integer as its digits. Red if a
    /// fraction or a missing field is read as a key.
    #[test]
    fn a_field_holds_a_text_or_an_integer() {
        assert_eq!(key_in(r#"{"room":"r1"}"#, "room").as_deref(), Ok("r1"));
        assert_eq!(key_in(r#"{"room":-12}"#, "room").as_deref(), Ok("-12"));
        assert!(key_in(r#"{"room":1.5}"#, "room").is_err());
        assert!(key_in(r#"{"other":"r1"}"#, "room").is_err());
        assert_eq!(
            bounded("r1".to_string(), 1),
            Err("its key is 2 bytes, more than the 1 a key of this pool holds".to_string())
        );
    }

    /// An envelope whose data is nothing but opening brackets names no key, and is refused as one
    /// that is no JSON is, on an eighth of the stack a Rust thread has unless it is told another:
    /// the pool reads a sender's data for its key before any machine does. Red, by the end of the
    /// process, if `key_in` reads it by a reader with no bound.
    #[test]
    fn data_of_brackets_names_no_key_and_spends_no_stack() {
        const SMALL_STACK: usize = 256 * 1024;
        std::thread::Builder::new()
            .stack_size(SMALL_STACK)
            .spawn(|| {
                for text in ["[".repeat(200_000), r#"{"room":"#.repeat(200_000)] {
                    assert_eq!(
                        key_in(&text, "room"),
                        Err(
                            "its data is nested deeper than the 64 levels a JSON text is read to"
                                .to_string()
                        )
                    );
                }
            })
            .expect("a thread of a small stack")
            .join()
            .expect("the data was answered");
    }
}
