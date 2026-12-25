// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Each `test-port-type` a suite reaches as a TTCN-3 message port type
//! (docs/SCE_TEST_PROFILE.md §2.2, §9.2 E3, §11.3): its messages in document
//! order, each with its direction stated, so the port type's `in` and `out`
//! lists are stated explicitly, as Eclipse Titan requires
//! (ADR 0091 answer 1).
//!
//! What is written is a model of the port type ([`PortTypeView`]); the
//! template `ttcn3/port_type.ttcn.jinja2` spells it.

use serde::Serialize;

use super::behaviour::Source;
use super::names::{Declared, Namespace};
use super::reach::Reach;
use super::types::{message_type_expr, Site, TypeExpr};
use crate::forge::error::{ForgeError, Located};
use crate::forge::model::ForgeDocument;

/// A port type as the export writes it.
#[derive(Debug, Clone, Serialize)]
pub struct PortTypeView {
    pub name: String,
    pub messages: Vec<MessageView>,
    /// The port type's document, which E3 translates whole.
    pub source: Source,
}

/// One message of a port type: its direction (`in`, `out` or `inout`) and
/// the record it is a value of, or the octets message type of its bound
/// (docs/adr/0102, amendment of 2026-12-23).
#[derive(Debug, Clone, Serialize)]
pub struct MessageView {
    pub direction: &'static str,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
}

/// Each port type the suite reaches, in the order of their names, every name
/// it writes entered in `names`.
pub(super) fn port_types(
    reach: &Reach,
    names: &mut Namespace,
) -> Result<Vec<PortTypeView>, Located<ForgeError>> {
    let mut views = Vec::new();
    for document in reach.sorted() {
        let ForgeDocument::TestPortType(port_type) = &document.parsed.document else {
            continue;
        };
        let origin = document.origin();
        names.definition(
            &document.name,
            Declared::read("the port type", origin.clone()),
        )?;
        // What a map hands the system adapter is a parameter list of the port
        // type (-1 §6.2.9), which the export does not write yet
        // (docs/adr/0247, D12): a module without it would map a port that is
        // told nothing.
        if let Some(parameter) = port_type.map_parameters.first() {
            return Err(Site {
                origin: origin.at(parameter.source_line),
                subject: format!("test-port-type '{}'", port_type.name),
            }
            .refuse(format!(
                "its <sce:map-parameter> '{}' is not exported to TTCN-3 yet (docs/adr/0247, D12)",
                parameter.id
            )));
        }
        let mut messages = Vec::new();
        for message in &port_type.messages {
            let site = Site {
                origin: origin.at(message.source_line),
                subject: format!(
                    "test-port-type '{}': the message '{}'",
                    port_type.name, message.schema
                ),
            };
            messages.push(MessageView {
                direction: message.direction.as_attr(),
                ty: message_type_expr(message, &document.scope, &site)?,
            });
        }
        views.push(PortTypeView {
            name: document.name.clone(),
            messages,
            source: document.source("E3"),
        });
    }
    Ok(views)
}
