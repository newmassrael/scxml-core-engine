// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Each `test-port-type` a suite reaches as a TTCN-3 message port type
//! (docs/SCE_TEST_PROFILE.md §2.2, §9.2 E3, §11.3): its messages in document
//! order, each with its direction stated, so the port type's `in` and `out`
//! lists are stated explicitly, as Eclipse Titan requires
//! (ADR 0091 answer 1), and last, where it takes in what the system under test
//! sends as octets, the record of those no codec reads (docs/adr/0102,
//! amendment of 2026-12-26); and its map parameters in document order, as the
//! `map param` list of the port type (docs/adr/0247, D12; -1 §6.2.9).
//!
//! What is written is a model of the port type ([`PortTypeView`]); the
//! template `ttcn3/port_type.ttcn.jinja2` spells it.

use serde::Serialize;

use super::behaviour::Source;
use super::names::{Declared, Namespace};
use super::reach::Reach;
use super::types::{message_type_expr, takes_octets, type_expr, Site, TypeExpr, UNREADABLE_OCTETS};
use crate::forge::error::{ForgeError, Located};
use crate::forge::model::{ForgeDocument, TestMessageDirection};

/// A port type as the export writes it.
#[derive(Debug, Clone, Serialize)]
pub struct PortTypeView {
    pub name: String,
    pub messages: Vec<MessageView>,
    /// What a `map` of a system port of the type hands the system adapter,
    /// its `map param` list; none where the type declares none.
    pub map_parameters: Vec<MapParameterView>,
    /// The port type's document, which E3 translates whole.
    pub source: Source,
}

/// One message of a port type: its direction (`in`, `out` or `inout`) and
/// the record it is a value of, or the octets message type of its bound
/// (docs/adr/0102, amendment of 2026-12-23), or the record of octets no codec
/// reads.
#[derive(Debug, Clone, Serialize)]
pub struct MessageView {
    pub direction: &'static str,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
}

/// One map parameter of a port type: a formal `in` parameter of its `map param`
/// list.
#[derive(Debug, Clone, Serialize)]
pub struct MapParameterView {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
}

/// Each port type the suite reaches, in the order of their names, every name
/// it writes entered in `names`. A port type is a scope below the module
/// definitions (-1 §5.2.0), so a map parameter named as one of them, a module
/// parameter of the suite among them, is refused.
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
        if takes_octets(port_type, &document.parsed.imports) {
            messages.push(MessageView {
                direction: TestMessageDirection::In.as_attr(),
                ty: TypeExpr::Ref {
                    name: UNREADABLE_OCTETS.to_string(),
                },
            });
        }
        let mut map_parameters = Vec::new();
        for parameter in &port_type.map_parameters {
            let origin = origin.at(parameter.source_line);
            names.nested(
                &parameter.id,
                Declared::read("the map parameter", origin.clone()),
            )?;
            let site = Site {
                origin,
                subject: format!(
                    "test-port-type '{}': the map parameter '{}'",
                    port_type.name, parameter.id
                ),
            };
            map_parameters.push(MapParameterView {
                name: parameter.id.clone(),
                ty: type_expr(&parameter.parameter_type, &document.scope, &site)?,
            });
        }
        views.push(PortTypeView {
            name: document.name.clone(),
            messages,
            map_parameters,
            source: document.source("E3"),
        });
    }
    Ok(views)
}
