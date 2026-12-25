// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the scenarios know of a directory (docs/adr/0238, step 8, items 5 and 6;
//! tests/server/deployments/provisioning): the facts an endpoint for provisioning says into the
//! observed stream [`STREAM`] ([`read_facts`]), and what a reader that follows them one by one holds
//! ([`Directory`]).
//!
//! A reader refuses a fact that names what it does not hold, so a stream it follows to its end is
//! one whose every beginning makes sense: that is what the order of the facts of one write promises
//! it.

use std::collections::{BTreeMap, BTreeSet};

use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::{JournalStore, Stream};

/// The observed stream the endpoint of the deployment `provisioning` says its facts into.
pub const STREAM: &str = "directory";

/// What the deployment says of the endpoint: the address its clients reach it by, and the issuer
/// its persons are of.
pub const ADDRESS: &str = "https://people.example/scim/v2";
pub const ISSUER: &str = "https://login.example/tenant";

/// The event of each fact, and the description of its record
/// (`sce_build::forge::payload_record::describe`).
const RECORDS: [(&str, &str); 6] = [
    (
        "directory.person_changed",
        r#"{"record":[["at",false,{"int":64},null],["active",false,{"bool":{}},null],["issuer",false,{"text":1024},null],["account",false,{"text":128},null],["subject",true,{"text":256},null]]}"#,
    ),
    (
        "directory.person_removed",
        r#"{"record":[["at",false,{"int":64},null],["issuer",false,{"text":1024},null],["account",false,{"text":128},null],["subject",true,{"text":256},null]]}"#,
    ),
    (
        "directory.group_changed",
        r#"{"record":[["at",false,{"int":64},null],["key",true,{"text":256},null],["name",false,{"text":1024},null],["group",false,{"text":128},null]]}"#,
    ),
    (
        "directory.group_removed",
        r#"{"record":[["at",false,{"int":64},null],["key",true,{"text":256},null],["group",false,{"text":128},null]]}"#,
    ),
    (
        "directory.member_added",
        r#"{"record":[["at",false,{"int":64},null],["group",false,{"text":128},null],["account",false,{"text":128},null]]}"#,
    ),
    (
        "directory.member_removed",
        r#"{"record":[["at",false,{"int":64},null],["group",false,{"text":128},null],["account",false,{"text":128},null]]}"#,
    ),
];

/// What one entry of the stream says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    PersonChanged {
        account: String,
        subject: Option<String>,
        active: bool,
    },
    PersonRemoved {
        account: String,
        subject: Option<String>,
    },
    GroupChanged {
        group: String,
        key: Option<String>,
        name: String,
    },
    GroupRemoved {
        group: String,
        key: Option<String>,
    },
    MemberAdded {
        group: String,
        account: String,
    },
    MemberRemoved {
        group: String,
        account: String,
    },
}

/// An entry of the stream as a store keeps it: what it says, and what it is an entry of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The account, the group, or `<group>/<account>` for a membership.
    pub origin: String,
    /// The version of that thing it says.
    pub version: String,
    /// The moment it holds from.
    pub at_ms: i64,
    pub fact: Fact,
}

/// Every entry of [`STREAM`] in `store`, in the order of their positions; refused for an entry that
/// is no fact of a directory, one that names another issuer than [`ISSUER`], and one kept as holding
/// from another moment than it says.
pub fn read_facts(store: &impl JournalStore) -> Result<Vec<Said>, String> {
    let mut said = Vec::new();
    let mut after = 0;
    loop {
        let page = store
            .stream(Stream::Observed { name: STREAM }, after, 512)
            .map_err(|error| error.to_string())?;
        let Some(last) = page.entries.last().map(|entry| entry.position) else {
            return Ok(said);
        };
        for entry in page.entries {
            let at = format!("the entry at {}", entry.position);
            let (_, record) = RECORDS
                .iter()
                .find(|(event, _)| *event == entry.schema)
                .ok_or_else(|| format!("{at} is a {}", entry.schema))?;
            let record = sce_rust_runtime::record_cbor::decode(&entry.data, record)
                .map_err(|refusal| format!("{at}: {refusal:?}"))?;
            let record = json::parse(&record).map_err(|error| format!("{at}: {error}"))?;
            // A 64-bit integer is read back as the text of its digits (`record_cbor`).
            let at_ms = text(&record, "at")
                .and_then(|digits| digits.parse().ok())
                .ok_or_else(|| format!("{at} says no moment"))?;
            if entry.valid_ms != Some(at_ms) {
                return Err(format!(
                    "{at} is kept as holding from {:?} and says {at_ms}",
                    entry.valid_ms
                ));
            }
            let fact = fact_of(&entry.schema, &record)
                .ok_or_else(|| format!("{at} is a {} that says {record:?}", entry.schema))?;
            said.push(Said {
                origin: entry.origin.unwrap_or_default(),
                version: String::from_utf8_lossy(&entry.version).into_owned(),
                at_ms,
                fact,
            });
        }
        after = last;
    }
}

/// The text `record` holds as `name`.
fn text(record: &Value, name: &str) -> Option<String> {
    match record.member(name) {
        Some(Value::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

/// The text `record` holds as `name`, where it may hold none: the outer `None` is a record that
/// holds something else there, or an empty text, which no fact says for one that is absent.
fn text_if_any(record: &Value, name: &str) -> Option<Option<String>> {
    match record.member(name) {
        Some(Value::Null) => Some(None),
        Some(Value::Text(text)) if !text.is_empty() => Some(Some(text.clone())),
        _ => None,
    }
}

fn fact_of(event: &str, record: &Value) -> Option<Fact> {
    let of_the_issuer = || text(record, "issuer").filter(|issuer| issuer == ISSUER);
    Some(match event {
        "directory.person_changed" => {
            of_the_issuer()?;
            Fact::PersonChanged {
                account: text(record, "account")?,
                subject: text_if_any(record, "subject")?,
                active: match record.member("active")? {
                    Value::Bool(active) => *active,
                    _ => return None,
                },
            }
        }
        "directory.person_removed" => {
            of_the_issuer()?;
            Fact::PersonRemoved {
                account: text(record, "account")?,
                subject: text_if_any(record, "subject")?,
            }
        }
        "directory.group_changed" => Fact::GroupChanged {
            group: text(record, "group")?,
            key: text_if_any(record, "key")?,
            name: text(record, "name")?,
        },
        "directory.group_removed" => Fact::GroupRemoved {
            group: text(record, "group")?,
            key: text_if_any(record, "key")?,
        },
        "directory.member_added" => Fact::MemberAdded {
            group: text(record, "group")?,
            account: text(record, "account")?,
        },
        "directory.member_removed" => Fact::MemberRemoved {
            group: text(record, "group")?,
            account: text(record, "account")?,
        },
        _ => return None,
    })
}

/// What a reader holds of a directory after the facts it followed: the subject of each account and
/// whether it is in use, the key and the name of each group, and who is a member of which, as
/// `(group, account)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Directory {
    pub people: BTreeMap<String, (Option<String>, bool)>,
    pub groups: BTreeMap<String, (Option<String>, String)>,
    pub members: BTreeSet<(String, String)>,
}

impl Directory {
    /// Follow `fact`; refused, with what is held left as it was, when the fact names what is not
    /// held, ends what others still stand on, or says what is so already.
    pub fn follow(&mut self, fact: &Fact) -> Result<(), String> {
        let taken = match fact {
            Fact::PersonChanged {
                account,
                subject,
                active,
            } => {
                let now = (subject.clone(), *active);
                let changes = self.people.get(account) != Some(&now);
                self.people.insert(account.clone(), now);
                changes
            }
            Fact::PersonRemoved { account, subject } => {
                let member = self.members.iter().any(|(_, held)| held == account);
                let held = self
                    .people
                    .get(account)
                    .is_some_and(|(last, _)| last == subject);
                !member && held && self.people.remove(account).is_some()
            }
            Fact::GroupChanged { group, key, name } => {
                let now = (key.clone(), name.clone());
                let changes = self.groups.get(group) != Some(&now);
                self.groups.insert(group.clone(), now);
                changes
            }
            Fact::GroupRemoved { group, key } => {
                let member = self.members.iter().any(|(held, _)| held == group);
                let held = self.groups.get(group).is_some_and(|(last, _)| last == key);
                !member && held && self.groups.remove(group).is_some()
            }
            Fact::MemberAdded { group, account } => {
                self.groups.contains_key(group)
                    && self.people.contains_key(account)
                    && self.members.insert((group.clone(), account.clone()))
            }
            Fact::MemberRemoved { group, account } => {
                self.members.remove(&(group.clone(), account.clone()))
            }
        };
        if taken {
            Ok(())
        } else {
            Err(format!("{fact:?} does not follow {self:?}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(account: &str, active: bool) -> Fact {
        Fact::PersonChanged {
            account: account.to_string(),
            subject: Some(format!("ext-{account}")),
            active,
        }
    }

    fn gone(account: &str) -> Fact {
        Fact::PersonRemoved {
            account: account.to_string(),
            subject: Some(format!("ext-{account}")),
        }
    }

    fn group(name: &str) -> Fact {
        Fact::GroupChanged {
            group: "g".to_string(),
            key: None,
            name: name.to_string(),
        }
    }

    fn member(account: &str, begins: bool) -> Fact {
        let (group, account) = ("g".to_string(), account.to_string());
        if begins {
            Fact::MemberAdded { group, account }
        } else {
            Fact::MemberRemoved { group, account }
        }
    }

    fn followed(facts: &[Fact]) -> Result<Directory, String> {
        let mut held = Directory::default();
        facts.iter().try_for_each(|fact| held.follow(fact))?;
        Ok(held)
    }

    /// A reader follows what is said in an order that holds together, and refuses a membership of
    /// what it does not hold, the end of what a membership stands on, and a fact that says nothing
    /// new. Red if a scenario that follows the stream would pass over any of these.
    #[test]
    fn a_reader_refuses_a_fact_out_of_its_order() {
        let removed = Fact::GroupRemoved {
            group: "g".to_string(),
            key: None,
        };
        let held = followed(&[
            person("a", true),
            group("one"),
            member("a", true),
            person("a", false),
            group("two"),
        ])
        .expect("an order that holds together");
        assert_eq!(held.people["a"], (Some("ext-a".to_string()), false));
        assert_eq!(held.groups["g"], (None, "two".to_string()));
        assert_eq!(held.members.len(), 1);
        let emptied = followed(&[
            person("a", true),
            group("one"),
            member("a", true),
            member("a", false),
            gone("a"),
            removed.clone(),
        ]);
        assert_eq!(emptied, Ok(Directory::default()));

        let refused: [&[Fact]; 9] = [
            &[group("one"), member("a", true)],
            &[person("a", true), member("a", true)],
            &[person("a", true), group("one"), member("a", false)],
            &[
                person("a", true),
                group("one"),
                member("a", true),
                member("a", true),
            ],
            &[
                person("a", true),
                group("one"),
                member("a", true),
                gone("a"),
            ],
            &[
                person("a", true),
                group("one"),
                member("a", true),
                removed.clone(),
            ],
            &[gone("a")],
            &[removed],
            &[person("a", true), person("a", true)],
        ];
        for facts in refused {
            assert!(followed(facts).is_err(), "{facts:?}");
        }
    }
}
