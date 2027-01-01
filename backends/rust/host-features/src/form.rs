// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The multipart form an exchange sends as its body (RFC 7578; docs/adr/0150,
//! D4; docs/SCE_HOST_FEATURES.md, section 5): one part for each field of the
//! record the document hands over, in the order its schema declares them.
//!
//! - **A text or a number** is a part of its text, named by its field.
//! - **A blob** is a file part, its bytes streamed from the store the sessions
//!   are kept in, and a list of blobs a file part for each under the one name. A
//!   reference that names nothing is no part.
//! - **The boundary** is the base64url of 32 bytes the host draws, kept with the
//!   request, so a repeat sends the same bytes. No text of the form holds the
//!   delimiter it makes. A file is not searched for it: 32 drawn bytes occur at
//!   any one place of it with probability 2^-256, which is how the duty of RFC
//!   2046, section 5.1.1, is kept for bytes the host does not hold whole.

use base64ct::{Base64UrlUnpadded, Encoding};
use sce_rust_crypto::random::RandomSource;
use sce_rust_runtime::BlobRef;
use serde_json::{json, Value};

use crate::{NamedBounds, Params};

/// The type of a file whose reference names none (RFC 7578, section 4.4).
const ANY_BYTES: &str = "application/octet-stream";

/// One part of a form.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    /// The field it is of.
    name: String,
    holds: Holds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Holds {
    Text(String),
    File {
        /// The digest of its bytes, in lowercase hexadecimal; empty for a
        /// reference that names a handle, which no host may ask by.
        sha256: String,
        media_type: String,
        /// Its file name, empty for none.
        name: String,
    },
}

/// The form of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Form {
    /// Empty until the host has drawn one ([`Form::bounded`]).
    boundary: String,
    parts: Vec<Part>,
}

/// A stretch of a form as it is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stretch<'f> {
    Text(String),
    /// The bytes of the blob that has this digest.
    File(&'f str),
}

/// Whether `text` stands in a header of a part: no control character ends the
/// header or the line.
fn is_printed(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

impl Form {
    /// The form `params` hand over: `Ok(None)` for a request that sends none, and
    /// `Err` for one the host refuses, whose JSON is past its bound or is no
    /// record of the parts the build wrote, or whose reference names a media type
    /// or a file that stands in no header.
    pub(crate) fn given(params: &Params, bounds: &NamedBounds) -> Result<Option<Self>, ()> {
        let text = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
        let (form, declared) = (text("form"), text("form_parts"));
        if form.is_empty() && declared.is_empty() {
            return Ok(None);
        }
        if form.len() > bounds.http_form {
            return Err(());
        }
        let record: Value = serde_json::from_str(form).map_err(|_| ())?;
        let mut parts = Vec::new();
        for field in declared.split(';').filter(|field| !field.is_empty()) {
            let (name, kind) = field.split_once('=').ok_or(())?;
            let value = record.get(name).ok_or(())?;
            // A field that is absent is no part.
            if value.is_null() {
                continue;
            }
            let mut add = |holds: Holds| {
                parts.push(Part {
                    name: name.to_string(),
                    holds,
                });
            };
            match kind {
                "text" => add(Holds::Text(match value {
                    Value::String(text) => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => return Err(()),
                })),
                "blob" => file(value)?.into_iter().for_each(add),
                "blobs" => {
                    for value in value.as_array().ok_or(())? {
                        file(value)?.into_iter().for_each(&mut add);
                    }
                }
                _ => return Err(()),
            }
        }
        Ok(Some(Self {
            boundary: String::new(),
            parts,
        }))
    }

    /// The form under a boundary drawn from `random`; `None` where the source gives
    /// nothing, or a boundary whose delimiter a text of the form holds.
    pub(crate) fn bounded(mut self, random: &mut dyn RandomSource) -> Option<Self> {
        let mut drawn = [0u8; 32];
        if !random.fill(&mut drawn) {
            return None;
        }
        self.boundary = Base64UrlUnpadded::encode_string(&drawn);
        let delimiter = format!("--{}", self.boundary);
        let held = self.parts.iter().any(|part| match &part.holds {
            Holds::Text(text) => text.contains(&delimiter),
            Holds::File {
                media_type, name, ..
            } => media_type.contains(&delimiter) || name.contains(&delimiter),
        });
        (!held).then_some(self)
    }

    /// The value of the request's `Content-Type`.
    pub(crate) fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    /// The digest of each file, in the order they are sent.
    pub(crate) fn files(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|part| match &part.holds {
            Holds::Text(_) => None,
            Holds::File { sha256, .. } => Some(sha256.as_str()),
        })
    }

    /// The form as it is sent, each text as long as it can be.
    pub(crate) fn stretches(&self) -> Vec<Stretch<'_>> {
        let mut stretches = Vec::new();
        let mut text = String::new();
        for part in &self.parts {
            text += &format!(
                "--{}\r\nContent-Disposition: form-data; name=\"{}\"",
                self.boundary,
                quoted(&part.name)
            );
            match &part.holds {
                Holds::Text(value) => {
                    text += "\r\n\r\n";
                    text += value;
                }
                Holds::File {
                    sha256,
                    media_type,
                    name,
                } => {
                    // A part without a file name is read as a field and not as a
                    // file, so a file that has none is named as its field is.
                    let name = if name.is_empty() { &part.name } else { name };
                    let media_type = if media_type.is_empty() {
                        ANY_BYTES
                    } else {
                        media_type
                    };
                    text += &format!(
                        "; filename=\"{}\"\r\nContent-Type: {media_type}\r\n\r\n",
                        quoted(name)
                    );
                    stretches.push(Stretch::Text(std::mem::take(&mut text)));
                    stretches.push(Stretch::File(sha256));
                }
            }
            text += "\r\n";
        }
        text += &format!("--{}--\r\n", self.boundary);
        stretches.push(Stretch::Text(text));
        stretches
    }

    /// The form as the kept request holds it.
    pub(crate) fn kept(&self) -> Value {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|part| match &part.holds {
                Holds::Text(text) => json!([part.name, text]),
                Holds::File {
                    sha256,
                    media_type,
                    name,
                } => json!([part.name, sha256, media_type, name]),
            })
            .collect();
        json!({ "boundary": self.boundary, "parts": parts })
    }

    /// The form `kept` is, `None` for a value that is none.
    pub(crate) fn of_kept(kept: &Value) -> Option<Self> {
        let text = |value: &Value| value.as_str().map(str::to_string);
        let part = |kept: &Value| {
            Some(match kept.as_array()?.as_slice() {
                [name, value] => Part {
                    name: text(name)?,
                    holds: Holds::Text(text(value)?),
                },
                [name, sha256, media_type, file] => Part {
                    name: text(name)?,
                    holds: Holds::File {
                        sha256: text(sha256)?,
                        media_type: text(media_type)?,
                        name: text(file)?,
                    },
                },
                _ => return None,
            })
        };
        let parts = kept.get("parts")?.as_array()?;
        Some(Self {
            boundary: text(kept.get("boundary")?)?,
            parts: parts.iter().map(part).collect::<Option<_>>()?,
        })
    }
}

/// The file the reference `value` names, none for one that names nothing.
fn file(value: &Value) -> Result<Option<Holds>, ()> {
    let reference = BlobRef::read(&value.to_string()).ok_or(())?;
    if reference.names_nothing() {
        return Ok(None);
    }
    if !is_printed(&reference.media_type) || !is_printed(&reference.name) {
        return Err(());
    }
    Ok(Some(Holds::File {
        sha256: reference.blob().map(|blob| blob.sha256).unwrap_or_default(),
        media_type: reference.media_type,
        name: reference.name,
    }))
}

/// `name` within the quotes of a header of a part: percent-encoded where it would
/// end them (RFC 7578, section 2).
fn quoted(name: &str) -> String {
    name.replace('\\', "%5C").replace('"', "%22")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScriptedRandom;

    fn given(form: &Value, parts: &str) -> Result<Option<Form>, ()> {
        let params = [
            ("form".to_string(), form.to_string()),
            ("form_parts".to_string(), parts.to_string()),
        ];
        Form::given(&params.into_iter().collect(), &NamedBounds::LIBRARY)
    }

    fn photo(media_type: &str, name: &str) -> Value {
        json!({
            "handle": "", "size": "7", "sha256": "ab".repeat(32),
            "media_type": media_type, "name": name,
        })
    }

    /// Red if a name that holds a quote or a backslash ended its quotes, or a file of
    /// no name were a field.
    #[test]
    fn a_name_does_not_end_its_quotes_and_a_file_has_one() {
        let form = json!({ "a": photo("", "a\"b\\"), "b": photo("image/png", "") });
        let form = given(&form, "a=blob;b=blob").expect("a form").expect("one");
        let mut text = String::new();
        for stretch in form.stretches() {
            if let Stretch::Text(more) = stretch {
                text += &more;
            }
        }
        assert!(text.contains(
            "name=\"a\"; filename=\"a%22b%5C\"\r\nContent-Type: application/octet-stream\r\n"
        ));
        assert!(text.contains("name=\"b\"; filename=\"b\"\r\nContent-Type: image/png\r\n"));
    }

    /// Red if a header of a part could be ended by what a reference says of its blob,
    /// or a value that is no part were sent as one.
    #[test]
    fn what_stands_in_no_part_is_refused() {
        for bad in [photo("image/png\r\nX-More: 1", ""), photo("", "a\nb")] {
            assert_eq!(given(&json!({ "a": bad }), "a=blob"), Err(()), "{bad}");
        }
        for (form, parts) in [
            (json!({ "a": true }), "a=text"),
            (json!({}), "a=text"),
            (json!({ "a": "text" }), "a=blob"),
            (json!({ "a": photo("", "") }), "a=blobs"),
            (json!({ "a": "text" }), "a=other"),
            (json!({ "a": "a".repeat(16_384) }), "a=text"),
        ] {
            assert_eq!(given(&form, parts), Err(()), "{parts} of {form}");
        }
    }

    /// Red if a text that holds the delimiter ended the form early at its reader.
    #[test]
    fn a_boundary_whose_delimiter_a_text_holds_is_none() {
        let boundary = Base64UrlUnpadded::encode_string(&[7; 32]);
        let random = || {
            let mut random = ScriptedRandom::new();
            random.set(&[7; 32]);
            random
        };
        for (text, stands) in [("seven", true), (&*format!("a --{boundary} b"), false)] {
            let form = given(&json!({ "a": text }), "a=text");
            let form = form.expect("a form").expect("one");
            assert_eq!(form.bounded(&mut random()).is_some(), stands, "{text}");
        }
    }

    /// Red if a part of a kept form were another when it is sent again, or a field
    /// that is absent or a photo that names nothing were one.
    #[test]
    fn a_kept_form_reads_back_as_itself() {
        let form = json!({ "n": 12, "a": [photo("image/png", "sea.png"), photo("", "")], "b": null, "t": null });
        let form = given(&form, "n=text;a=blobs;b=blob;t=text")
            .expect("a form")
            .expect("one");
        assert_eq!(form.parts.len(), 3);
        assert_eq!(Form::of_kept(&form.kept()), Some(form));
        assert_eq!(
            Form::of_kept(&json!({ "parts": [["a"]], "boundary": "" })),
            None
        );
    }
}
