// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The secrets a configuration names, read once at the server's start.

use std::path::PathBuf;

use sce_rust_crypto::secret_file::{self, CREDENTIALS_VARIABLE};
use sce_rust_crypto::{bytes_of_hex, Zeroizing};

use crate::configuration::{SecretSource, KEY_BYTES};
use crate::exit::{self, Refusal};

/// The bytes of the secret `what` as `source` keeps them: a file's its owner alone may read, or a
/// variable's.
pub(crate) fn held(source: &SecretSource, what: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    match source {
        SecretSource::File(path) => {
            let credentials = std::env::var_os(CREDENTIALS_VARIABLE).map(PathBuf::from);
            secret_file::read(path, what, credentials.as_deref())
                .map(Zeroizing::new)
                .map_err(|error| Refusal::new(exit::CONFIG, error.to_string()))
        }
        SecretSource::Variable(name) => std::env::var(name)
            .map(|text| Zeroizing::new(text.into_bytes()))
            .map_err(|_| {
                Refusal::new(
                    exit::CONFIG,
                    format!("the variable {name} holds no text for {what}"),
                )
            }),
    }
}

/// The bytes `text` spells in hexadecimal, white space around the digits left out.
fn spelled(text: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let text = std::str::from_utf8(text).ok()?;
    bytes_of_hex(text.trim())
        .map(Zeroizing::new)
        .filter(|bytes| !bytes.is_empty())
}

/// A key of 32 bytes: the bytes themselves, or their 64 hexadecimal digits.
pub(crate) fn key(
    source: &SecretSource,
    what: &str,
) -> Result<Zeroizing<[u8; KEY_BYTES]>, Refusal> {
    let held = held(source, what)?;
    let bytes = if held.len() == KEY_BYTES {
        Some(held)
    } else {
        spelled(&held)
    };
    let mut key = Zeroizing::new([0u8; KEY_BYTES]);
    match bytes {
        Some(bytes) if bytes.len() == KEY_BYTES => {
            key.copy_from_slice(&bytes);
            Ok(key)
        }
        _ => Err(Refusal::new(
            exit::CONFIG,
            format!("{what} is not 32 bytes, nor their 64 hexadecimal digits"),
        )),
    }
}

/// A token of printed characters, the white space around it left out: what is written to a file by
/// hand ends with a line's end.
pub(crate) fn token(source: &SecretSource, what: &str) -> Result<Zeroizing<String>, Refusal> {
    let held = held(source, what)?;
    std::str::from_utf8(&held)
        .map(|text| Zeroizing::new(text.trim().to_string()))
        .map_err(|_| Refusal::new(exit::CONFIG, format!("{what} is no text")))
}

/// A key of any length, in hexadecimal digits.
pub(crate) fn key_of_any_length(
    source: &SecretSource,
    what: &str,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    spelled(&held(source, what)?)
        .ok_or_else(|| Refusal::new(exit::CONFIG, format!("{what} is not hexadecimal digits")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(name: &str, contents: &[u8]) -> (PathBuf, SecretSource) {
        let directory = std::env::temp_dir().join(format!(
            "sce-server-secrets-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        let path = directory.join("key");
        secret_file::create(&path, "the key", contents).expect("a key of its owner's");
        (directory, SecretSource::File(path))
    }

    /// Red if a token keeps the end of the line it is written on, which no request carries.
    #[test]
    fn a_token_is_the_text_of_its_file_without_the_space_around_it() {
        let (directory, source) = written("token", b"abc-1\n");
        assert_eq!(*token(&source, "the token").expect("a token"), "abc-1");
        std::fs::remove_dir_all(directory).expect("the scratch directory");
        let (directory, source) = written("bytes", &[0xff, 0xfe]);
        let refused = token(&source, "the token").expect_err("bytes that are no text");
        assert_eq!(refused.status(), exit::CONFIG);
        std::fs::remove_dir_all(directory).expect("the scratch directory");
    }

    /// A key is taken raw or spelled, and one of another length is refused with no byte of it said.
    #[test]
    fn a_key_is_32_bytes_or_their_digits() {
        let spelled = format!("{}\n", "0f".repeat(KEY_BYTES));
        for contents in [&[0x0f; KEY_BYTES][..], spelled.as_bytes()] {
            let (directory, source) = written("taken", contents);
            assert_eq!(*key(&source, "the key").expect("a key"), [0x0f; KEY_BYTES]);
            std::fs::remove_dir_all(directory).expect("the scratch directory");
        }
        let (directory, source) = written("short", b"abcdef");
        let refused = key(&source, "the key").expect_err("three bytes are no key");
        assert_eq!(refused.status(), exit::CONFIG);
        assert!(!refused.text().contains("abcdef"), "{refused}");
        assert_eq!(
            *key_of_any_length(&source, "the key").expect("three bytes are a MAC key"),
            [0xab, 0xcd, 0xef]
        );
        std::fs::remove_dir_all(directory).expect("the scratch directory");
    }

    #[test]
    fn a_variable_that_is_not_set_is_named() {
        let source = SecretSource::Variable("SCE_SERVER_NO_SUCH_VARIABLE".to_string());
        let refused = held(&source, "the key-encryption key").expect_err("no variable");
        assert!(refused.text().contains("SCE_SERVER_NO_SUCH_VARIABLE"));
        assert!(refused.text().contains("the key-encryption key"));
    }
}
