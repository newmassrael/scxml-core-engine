// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view a machine holds whose pages its host answers requests for
//! (docs/adr/0194, D7), as its document fits it: a deployment lists the variable
//! that holds the view and the request a client asks for a page by
//! (`readable:`), and the document imports the schema of each side of it.
//!
//! - **The request** declares the view's parameters, each by its name and of
//!   its type, `after`, an optional value of the page's seek key, and `limit`, an
//!   unsigned integer; and beside them only what the deployment reads out of
//!   any request: the key of its session, and the position it waits for.
//! - **The answer** is the page: its schema is the document the view's
//!   `<sce:page>` names.
//! - **The document takes no transition on the request**: the host answers it
//!   from the view, and no event of its name reaches the machine.
//! - **Whose page it is.** A view with a viewer is read as the person, the
//!   instance or the principal that asks, whose subject is an identity of the
//!   view's viewers ([`SubjectIdentity`]); a view without one is the same for
//!   everyone. Of a view of principals the deployment gives each kind it names,
//!   and no other, the issuer that vouches for it.
//!
//! What does not fit is told in a sentence, which the deployment that lists the
//! view is refused with (`view/readable-mismatch`).

use std::collections::BTreeSet;

use super::held::{ResolvedPage, ResolvedView, ViewIdentity};
use super::identity::SubjectIdentity;
use crate::forge::model::{SceType, ViewerOf};
use crate::forge::value_type::{fits, ScopedRecord, TypeScope, ValueType};
use crate::model::SCXMLModel;

/// The field of a request that holds the seek key its page is read after.
pub const AFTER: &str = "after";

/// The field of a request that holds the most rows its page shows.
pub const LIMIT: &str = "limit";

/// What a deployment lists of a view whose pages it lets clients ask for
/// (docs/adr/0194, D7).
#[derive(Debug, Clone, Copy)]
pub struct Listed<'a> {
    /// The variable that holds the view.
    pub value: &'a str,
    /// The request a client sends for a page.
    pub event: &'a str,
    /// The event the page goes back as.
    pub reply: &'a str,
    /// The fields the deployment reads out of every request of the machine: the
    /// key of its session and the position it waits for.
    pub read_by_the_host: &'a [String],
    /// The viewers it keeps for those who read, where it lists a view with a
    /// viewer.
    pub viewers: Option<ListedViewers<'a>>,
}

/// What a deployment writes in place of an issuer for a kind that has one principal
/// alone (docs/adr/0194, the amendment of 2026-12-27, A2): no one vouches for it, the
/// machine that quotes it states it.
pub const SINGLE: &str = "single";

/// The kind of the viewers of a view of persons, which a deployment that has them
/// quoted gives an issuer as it does each kind a view of principals names.
const PERSON: &str = "person";

/// The viewers a deployment lets a machine keep for those who read a view with a
/// viewer (docs/adr/0194, D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedViewers<'a> {
    /// Whether the machine that asks quotes whom it asks for (`viewer: quoted`), and
    /// not the server's own word of the one that asks (`viewer: principal`).
    pub quoted: bool,
    /// Each kind of principal it lets read, with the issuer that vouches for it, or
    /// [`SINGLE`]; none where it names none.
    pub kinds: &'a [(String, String)],
    /// The most kept at once.
    pub max_viewers: u32,
    /// How long one is kept past its last read, in milliseconds.
    pub read_hold_ms: u64,
}

/// A view whose pages the machine's host answers requests for, resolved against
/// the document ([`resolve`]): what the machine is generated to answer one by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadableView {
    /// The variable that holds the view.
    pub value: String,
    /// The request a client sends for a page.
    pub event: String,
    /// The alias the document imports the request's record under.
    pub request: String,
    /// The alias the document imports the page's record under.
    pub page: String,
    /// Whose page it is, for a view with a viewer.
    pub viewer: Option<ReadViewer>,
}

/// The viewers of a view that read its pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadViewer {
    /// Who a viewer is: what of the one that asks is its identity.
    pub of: ViewerOf,
    /// The most kept at once.
    pub max_viewers: u32,
    /// How long one is kept past its last read, in milliseconds.
    pub read_hold_ms: u64,
}

/// The view `listed` names, read by pages at a request, or why the document
/// `model` does not fit it so.
pub fn resolve(model: &SCXMLModel, listed: &Listed<'_>) -> Result<ReadableView, String> {
    let Listed {
        value,
        event,
        reply,
        read_by_the_host,
        viewers,
    } = *listed;
    let held = model
        .views
        .iter()
        .find(|held| held.id == value)
        .ok_or_else(|| {
            format!("'{value}' is no variable of the machine's document that holds a view")
        })?;
    let view = held.resolved.as_ref().ok_or_else(|| {
        format!(
            "'{value}' holds the view '{}', which the build has not read with the document's \
             imports",
            held.view
        )
    })?;
    let page = view.page.as_ref().ok_or_else(|| {
        format!(
            "'{value}' holds the view '{}', which declares no page (`<sce:page>`), so no page \
             of it can be asked for",
            held.view
        )
    })?;
    let viewer = whose(view, viewers)
        .map_err(|why| format!("'{value}' holds the view '{}', {why}", held.view))?;
    if let Some(state) = model.states.values().find(|state| {
        state.transitions.iter().any(|transition| {
            transition
                .event
                .split_whitespace()
                .any(|descriptor| descriptor == event)
        })
    }) {
        return Err(format!(
            "the state '{}' of the machine's document takes a transition on '{event}', the \
             request the host answers from the view, which never reaches the machine",
            state.id
        ));
    }
    let scope = crate::forge::value_path::statechart_scope(model);
    let (request, asked) = imported(model, &scope, event)?;
    declares(asked, page, read_by_the_host).map_err(|why| {
        format!("the schema of the request '{event}', the document's '{request}', {why}")
    })?;
    let (answer, answered) = imported(model, &scope, reply)?;
    if answered.identity != page.record.identity {
        return Err(format!(
            "the schema of the answer '{reply}', the document's '{answer}', is the record '{}', \
             and a page of the view is the record '{}': the answer is the page, one document",
            answered.name, page.record.name
        ));
    }
    Ok(ReadableView {
        value: value.to_string(),
        event: event.to_string(),
        request: request.to_string(),
        page: answer.to_string(),
        viewer,
    })
}

/// Whose page a read of `view` is, where the deployment keeps `viewers` for those
/// who read it, or why the two do not fit.
fn whose(
    view: &ResolvedView,
    viewers: Option<ListedViewers<'_>>,
) -> Result<Option<ReadViewer>, String> {
    match (&view.viewer, viewers) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(
            "which has no viewer, and the entry says whose word a viewer is taken from \
             (`viewer:`): its page is the same for everyone, so list the open machines whose \
             instances may ask"
                .to_string(),
        ),
        (Some(_), None) => Err(
            "which shows each viewer the rows it may see, and the entry says of none who that is: \
             write `audience: viewer` and whose word it is (`viewer:`)"
                .to_string(),
        ),
        (Some(of), Some(kept)) => {
            vouched(of, kept.kinds, kept.quoted)?;
            let identity = view.viewer_identity.as_ref().ok_or_else(|| {
                "whose viewers are named by no document of relations (docs/adr/0151, D5)"
                    .to_string()
            })?;
            if SubjectIdentity::of(identity).is_none() {
                return Err(format!(
                    "whose viewers are named by `{identity}`, and who asks is told the host as a \
                     text: name them by a `string[B]` or by an unsigned integer"
                ));
            }
            Ok(Some(ReadViewer {
                of: of.clone(),
                max_viewers: kept.max_viewers,
                read_hold_ms: kept.read_hold_ms,
            }))
        }
    }
}

/// Refuse the `issuers` a deployment gives the kinds of principal a viewer is one of,
/// where they are not one for each kind `of` names (docs/adr/0194, the amendment of
/// 2026-12-27, A2). A view of persons names none where the server itself proves them, and
/// the one kind `person` where they are `quoted`: a subject says who it is within its
/// issuer alone, and the machine that quotes may know several.
fn vouched(of: &ViewerOf, issuers: &[(String, String)], quoted: bool) -> Result<(), String> {
    let kinds: Vec<&str> = match (of, quoted) {
        (ViewerOf::Person | ViewerOf::Instance, false) => {
            return match issuers.first() {
                None => Ok(()),
                Some((kind, _)) => Err(format!(
                    "whose viewer is `{of}`, one kind, and the entry gives the kind '{kind}' an \
                     issuer (`kinds:`), which a view of principals alone has: remove `kinds:`"
                )),
            }
        }
        (ViewerOf::Instance, true) => {
            return Err(format!(
                "whose viewer is `{of}`, the one that asks, which the server itself knows and \
                 no machine quotes (`viewer: quoted`): write `viewer: principal`"
            ))
        }
        (ViewerOf::Person, true) => {
            if issuers.iter().any(|(_, issuer)| issuer == SINGLE) {
                return Err(format!(
                    "whose viewer is `{of}`, one of many, and the entry says a kind is of one \
                     principal (`{SINGLE}`): write the issuer that vouches for its persons"
                ));
            }
            vec![PERSON]
        }
        (ViewerOf::Principal { kinds }, _) => kinds.iter().map(String::as_str).collect(),
    };
    if let Some((kind, _)) = issuers
        .iter()
        .find(|(kind, _)| !kinds.contains(&kind.as_str()))
    {
        return Err(format!(
            "whose viewer is a {of}, and the entry gives the kind '{kind}' an issuer, which the \
             view does not name"
        ));
    }
    match kinds
        .iter()
        .find(|kind| !issuers.iter().any(|(given, _)| given == *kind))
    {
        Some(kind) => Err(format!(
            "whose viewer is a {of}, and the entry gives the kind '{kind}' no issuer that \
             vouches for it: write `kinds: {{ {kind}: <issuer> }}`"
        )),
        None => Ok(()),
    }
}

/// The alias the document imports the record of the event `event` under, and the
/// record.
fn imported<'m>(
    model: &'m SCXMLModel,
    scope: &'m TypeScope,
    event: &str,
) -> Result<(&'m str, &'m ScopedRecord), String> {
    model
        .imported_records
        .iter()
        .filter(|(_, schema)| schema.event_name == event)
        .find_map(|(alias, _)| Some((alias.as_str(), scope.records.get(alias)?)))
        .ok_or_else(|| {
            format!(
                "the machine's document imports no event schema of '{event}': import it with \
                 <sce:import kind=\"event-schema\">"
            )
        })
}

/// Hold the request's record `asked` to what a read of `page` takes: each
/// parameter of the view by its name and type, `after`, `limit`, and nothing
/// else but what the host reads (`read_by_the_host`).
fn declares(
    asked: &ScopedRecord,
    page: &ResolvedPage,
    read_by_the_host: &[String],
) -> Result<(), String> {
    if let Some((name, _)) = page
        .parameters
        .iter()
        .find(|(name, _)| name == AFTER || name == LIMIT)
    {
        return Err(format!(
            "cannot supply the view's parameter '{name}': the field of that name says how a \
             page is cut, so rename the parameter"
        ));
    }
    let field = |name: &str| {
        asked
            .fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, ty)| ty)
    };
    for (name, ty) in &page.parameters {
        let held = field(name)
            .ok_or_else(|| format!("declares no field '{name}', a parameter of the view"))?;
        // Each fits the other, so the two are one type and no value of either is
        // refused by the other.
        let one_type = fits(
            held,
            ty,
            &ViewIdentity {
                machine: &asked.scope,
                view: &page.scope,
            },
        )
        .is_ok()
            && fits(
                ty,
                held,
                &ViewIdentity {
                    machine: &page.scope,
                    view: &asked.scope,
                },
            )
            .is_ok();
        if !one_type {
            return Err(format!(
                "declares '{name}' of `{held}`, and the view's parameter is of `{ty}`"
            ));
        }
    }
    let after = field(AFTER);
    let after_is_the_seek_key = match after {
        Some(ValueType::Optional { elem }) => match elem.as_ref() {
            ValueType::Record { alias } => asked
                .scope
                .records
                .get(alias)
                .is_some_and(|record| record.identity == page.after.identity),
            _ => false,
        },
        _ => false,
    };
    if !after_is_the_seek_key {
        return Err(format!(
            "declares {}, and a page is read after an optional value of the record '{}'",
            after.map_or_else(
                || format!("no field '{AFTER}'"),
                |ty| format!("'{AFTER}' of `{ty}`")
            ),
            page.after.name
        ));
    }
    let limit = field(LIMIT);
    if !matches!(
        limit.and_then(ValueType::scalar),
        Some(SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64)
    ) {
        return Err(format!(
            "declares {}, and the most rows a page shows are an unsigned integer",
            limit.map_or_else(
                || format!("no field '{LIMIT}'"),
                |ty| format!("'{LIMIT}' of `{ty}`")
            )
        ));
    }
    let read: BTreeSet<&str> = page
        .parameters
        .iter()
        .map(|(name, _)| name.as_str())
        .chain([AFTER, LIMIT])
        .chain(read_by_the_host.iter().map(String::as_str))
        .collect();
    match asked
        .fields
        .iter()
        .find(|(name, _)| !read.contains(name.as_str()))
    {
        Some((name, _)) => Err(format!(
            "declares the field '{name}', which is no parameter of the view and which nothing \
             reads"
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/adr/0194, the amendment of 2026-12-27, A1 and A2: who a machine quotes is a person of
    /// one issuer or a principal of a kind the view names, and an instance is told by nobody but
    /// itself. Red if a view of instances is read for one that is quoted.
    #[test]
    fn nobody_quotes_an_instance() {
        let given = |kind: &str, issuer: &str| [(kind.to_string(), issuer.to_string())];
        let why = vouched(&ViewerOf::Instance, &[], true).expect_err("nobody quotes one");
        assert!(why.contains("no machine quotes"), "{why}");
        assert_eq!(vouched(&ViewerOf::Instance, &[], false), Ok(()));

        let one = ViewerOf::Principal {
            kinds: ["anonymous".to_string()].into(),
        };
        assert_eq!(vouched(&one, &given("anonymous", SINGLE), true), Ok(()));
        assert_eq!(
            vouched(&ViewerOf::Person, &given("person", "urn:id"), true),
            Ok(())
        );
        let why = vouched(&ViewerOf::Person, &given("person", "urn:id"), false)
            .expect_err("the server itself knows a person");
        assert!(why.contains("remove `kinds:`"), "{why}");
        let why = vouched(&ViewerOf::Person, &given("user", "urn:id"), true)
            .expect_err("a person is of no kind the view does not name");
        assert!(why.contains("the kind 'user' an issuer"), "{why}");
    }
}
