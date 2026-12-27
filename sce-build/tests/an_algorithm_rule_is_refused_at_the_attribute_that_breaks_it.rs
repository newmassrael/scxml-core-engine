// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A rule an algorithm document breaks is refused where the author broke
//! it: at the attribute, on the row and column it is written at.
//!
//! # What was wrong
//!
//! The algorithm kind judges some rules only once its body is read — a
//! parameter is read-only, a `bytes` buffer and its `capacity` agree with
//! the signature — and those refusals were placed at `<sce:body>`, the one
//! element the check still held: "the nearest container element the
//! diagnostic can point to without re-threading nodes through the IR".
//! Measured 2026-09-23, every one of them named a row that did not hold its
//! token, so `SCE_ERROR_CONTRACT.md` §3.1.1 — `actual` occurs on the line
//! the record names — failed for each, and a scalar's stray `capacity` was
//! reported as the text `(present)`, which no document contains.
//!
//! Four integer attributes (`capacity`, `max-iter`, `returns-max-size`,
//! `max-count`) were read so that a value outside `u32` became ABSENT. The
//! schema's integer types are unbounded, so `4294967296` passed it and then
//! vanished: a `max-iter` bound was dropped, a buffer's `capacity` was
//! reported missing. And `returns-max-size` on a return that is not `bytes`
//! was accepted and dropped, on the algorithm's signature and on a
//! procedure's `<sce:helper>` alike.
//!
//! # What is held
//!
//! Each case writes the attribute on a row its element does not start on,
//! so a record placed at the element — or at `<sce:body>` — is caught.
//! `actual` must also occur on the row the record names, read off the
//! document rather than off the fixture's claim.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

fn codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

/// One document, and where in it the refused attribute is written.
struct Case {
    file: &'static str,
    document: &'static str,
    code: &'static str,
    line: u64,
    /// The column the attribute that breaks the rule starts at; the record
    /// stands where its `actual` begins inside it ([`expected_col`]).
    col: u64,
    /// The value as the document spells it on `line` — `None` when the
    /// refusal is of something not written at all (a missing attribute).
    actual: Option<&'static str>,
}

/// A parameter assigned inside a nested block, its name on the assign's
/// second row.
const LVALUE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_lvalue" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="uint16" init="0"/>
    <sce:if cond="x === 0">
      <sce:assign expr="1"
                  target="data"/>
    </sce:if>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// A scalar local with a `capacity`, which only a `bytes` buffer takes.
const SCALAR_CAPACITY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_scalar_capacity" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="uint16" init="0"
             capacity="4"/>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// A `bytes` return with no `returns-max-size` — refused at the
/// `<sce:return>`, which is where the attribute belongs.
const RETURN_WITHOUT_CAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_return_without_cap" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return
        type="bytes"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes" capacity="4"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `returns-max-size` on a scalar return, which has no buffer to bound.
const SCALAR_RETURN_CAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_scalar_return_cap" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"
                returns-max-size="8"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="data"/>
  </sce:body>
</scxml>
"#;

/// A `bytes` buffer with no `capacity` — refused at its `<sce:var>`.
const BUFFER_WITHOUT_CAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_buffer_without_cap" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="bytes" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out"
             type="bytes"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A buffer whose `capacity` is not the signature's `returns-max-size`.
const CAPACITY_MISMATCH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_capacity_mismatch" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="bytes" returns-max-size="16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes"
             capacity="8"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `capacity` one past `u32::MAX`, which the unbounded schema type admits.
const CAPACITY_OVERFLOW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_capacity_overflow" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="bytes" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes"
             capacity="4294967296"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `max-iter` one past `u32::MAX` — the bound that used to vanish.
const MAX_ITER_OVERFLOW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_max_iter_overflow" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="uint16" init="0"/>
    <sce:while cond="x &lt; 3"
               max-iter="4294967296">
      <sce:assign target="x" expr="x + 1"/>
    </sce:while>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// A `max-iter` that subtracts from a named limit, which no term of named
/// limits holds (docs/adr/0118, D2; docs/adr/0169, the amendment of
/// 2026-12-22).
const MAX_ITER_SUBTRACTED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_max_iter_subtracted" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="uint16" init="0"/>
    <sce:while cond="x &lt; 3"
               max-iter="merge_values=512 - 1">
      <sce:assign target="x" expr="x + 1"/>
    </sce:while>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// A `<sce:while>` that states no `max-iter`: refused on its `cond`, the
/// row the loop is read from (docs/adr/0169, D2).
const WHILE_UNBOUNDED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_while_unbounded" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="uint16" init="0"/>
    <sce:while
               cond="x !== data">
      <sce:assign target="x" expr="x + 1"/>
    </sce:while>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// A byte string parameter that states no bound: refused at its `type`
/// (docs/adr/0169, D2.4).
const PARAM_UNBOUNDED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_param_unbounded" version="1.0">
  <sce:signature>
    <sce:param name="data"
               type="bytes"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(data)"/>
  </sce:body>
</scxml>
"#;

/// A procedure helper returning a scalar, with a `returns-max-size`.
const HELPER_CAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="procedure" name="probe_helper_cap" initial="start">
  <datamodel>
    <data id="value" sce:type="uint8" sce:direction="in"/>
    <sce:helper name="scale" args="uint8" returns="uint16"
                sce:returns-max-size="8"/>
  </datamodel>
  <state id="start">
    <transition event="go" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#;

/// A second `bytes` buffer — refused at the second: a byte buffer is built
/// only to be returned, and a working buffer is a `list<T>` (v2).
const EXTRA_BUFFER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_extra_buffer" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="bytes" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes" capacity="4"/>
    <sce:var type="bytes" capacity="4"
             name="spare"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `bytes` buffer in an algorithm that does not return `bytes`.
const BUFFER_NOT_RETURNED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_buffer_not_returned" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var type="bytes" capacity="4"
             name="out"/>
    <sce:return expr="data"/>
  </sce:body>
</scxml>
"#;

/// A list local returned by an algorithm whose signature returns a number —
/// refused at the return's value: a body that returns no list holds its list
/// locals and returns none of them (SCE_FORGE.md §4.12; docs/adr/0082,
/// section 8).
const RETURN_WORKING_LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_return_working_list" version="1.0">
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;int64&gt;[4]"/>
    <sce:append target="seen" expr="n"/>
    <sce:return
        expr="seen"/>
  </sce:body>
</scxml>
"#;

/// An element of a list of records read whole by index: a record is read
/// through a name — a foreach item — or by a field at an index, `xs[i].f`,
/// and `xs[i]` stands whole only as the `init` of a record local of its
/// record, never as an operand (SCE_FORGE.md §4.12).
///
/// ⚠ This slot held a `list<T>` PARAMETER, refused in v1 until
/// `f5868fe0a5` admitted one as a read-only view; the case kept expecting a
/// refusal of a document that had become legal. It then read `xs[0].wallTime`,
/// which became legal when a field of an element was admitted at an index.
const RECORD_LIST_INDEX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_list_index" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="xs" type="list&lt;record:Hlc&gt;[64]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return
        expr="xs[0] === xs[1]"/>
  </sce:body>
</scxml>
"#;

/// A foreach item assigned: it is an element of the collection it iterates,
/// read-only as that parameter is.
const FOREACH_ITEM_ASSIGN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_foreach_item_assign" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[64]"/>
    <sce:return type="int32"/>
  </sce:signature>
  <sce:body>
    <sce:foreach item="x" in="xs">
      <sce:assign expr="0"
                  target="x"/>
    </sce:foreach>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;

/// A list of records appended something that is not a record of its
/// schema by name — there is no record expression. `xs` states the output's
/// bound, so the append is proven within it and the element is what is judged.
const RECORD_LIST_APPEND_VALUE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_list_append_value" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="xs" type="list&lt;record:Hlc&gt;[4]"/>
    <sce:return type="list&lt;record:Hlc&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;record:Hlc&gt;" capacity="4"/>
    <sce:foreach item="x" in="xs">
      <sce:append target="out"
                  expr="x.wallTime"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `list<string>` return: an element with a length of its own.
const LIST_OF_STRING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_of_string" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return returns-max-size="4"
                type="list&lt;string&gt;"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="data"/>
  </sce:body>
</scxml>
"#;

/// A `list<int32>` buffer in an algorithm that returns `list<int64>` —
/// refused at the buffer's name, as a buffer that is not returned is.
const LIST_ELEM_MISMATCH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_elem_mismatch" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var type="list&lt;int32&gt;" capacity="4"
             name="out"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `<sce:test-vector>` on a list return, whose `value=` is one scalar.
const LIST_TEST_VECTOR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_test_vector" version="1.0">
  <sce:signature>
    <sce:param name="data" type="uint16"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;int64&gt;" capacity="4"/>
    <sce:return expr="out"/>
  </sce:body>
  <sce:test-vector hex="00"
                   value="1"/>
</scxml>
"#;

/// A list-returning algorithm the two call cases import. Accepted on its
/// own: a host may call it; another algorithm may not.
const LIST_CALLEE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_callee" version="1.0">
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;int64&gt;" capacity="4"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A `<sce:call>` of the list-returning algorithm by its alias.
const LIST_CALL_BY_ALIAS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_call_by_alias" version="1.0">
  <sce:import kind="algorithm" src="probe_list_callee.scxml" as="days"/>
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:call args="n"
              target="days"/>
    <sce:return expr="n"/>
  </sce:body>
</scxml>
"#;

/// The list-returning algorithm called inside an expression — refused at
/// the callee, from its host-only signature rather than an arity check
/// against the empty parameter list that signature carries.
const LIST_CALL_IN_EXPRESSION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_call_in_expression" version="1.0">
  <sce:import kind="algorithm" src="probe_list_callee.scxml" as="days"/>
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="int64"
             init="n + days(n)"/>
    <sce:return expr="x"/>
  </sce:body>
</scxml>
"#;

/// The same call from a validator — the stateless-import route every
/// non-algorithm kind registers its imports through.
const LIST_CALL_FROM_VALIDATOR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="validator" version="1.0">
  <sce:import src="probe_list_callee.scxml" kind="algorithm" as="days"/>
  <datamodel>
    <data id="raw" sce:type="int64" sce:direction="in"/>
    <data id="valid" sce:type="bool" sce:direction="out"
          sce:plausibility="days(raw) &gt; 0"/>
  </datamodel>
</scxml>
"#;

/// The same call spelled `alias.name` — the other route to the same callee.
const LIST_CALL_BY_NAME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_list_call_by_name" version="1.0">
  <sce:import kind="algorithm" src="probe_list_callee.scxml" as="days"/>
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:call args="n"
              target="days.probe_list_callee"/>
    <sce:return expr="n"/>
  </sce:body>
</scxml>
"#;

/// Documents a case imports, written beside the cases but not refusals
/// themselves.
/// A two-field event-schema the record cases type their values by.
const SCHEMA_HLC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_hlc" sce:event-name="hlc.stamp">
  <datamodel>
    <data id="wallTime" sce:type="int64" sce:direction="in"/>
    <data id="counter" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An event-schema with a `string` field that states no bound, which is no type
/// of the language (docs/adr/0086, section 1.4): refused where the schema is
/// read, at the field's type, before any record of it is named.
const SCHEMA_NAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_named" sce:event-name="named.thing">
  <datamodel>
    <data id="label" sce:type="string" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An event-schema with a `bytes` field, which no record carries.
const SCHEMA_BLOB: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_blob" sce:event-name="blob.thing">
  <datamodel>
    <data id="blob" sce:type="bytes" sce:max-size="4" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Event-schemas whose one `string` field is bounded, at eight and at four
/// UTF-8 bytes: the two ends of a copy the validator judges.
const SCHEMA_TEXT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_text" sce:event-name="text.thing">
  <datamodel>
    <data id="label" sce:type="string" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

const SCHEMA_SHORT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_short" sce:event-name="short.thing">
  <datamodel>
    <data id="label" sce:type="string" sce:max-size="4" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record parameter typed by a schema with a `bytes` field, which has no
/// operation a body can apply to it — refused at the `type` that names it.
const RECORD_BYTES_FIELD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_bytes_field" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_blob.scxml" as="Blob"/>
  <sce:signature>
    <sce:param name="b"
               type="record:Blob"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;

/// A record's text field read as a value — here the initial value of a string
/// local. v1 reads it only as an operand of `===` / `!==` and copies it whole
/// into another record's string field; refused at the field.
const RECORD_TEXT_AS_VALUE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_as_value" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_text.scxml" as="Text"/>
  <sce:signature>
    <sce:param name="t" type="record:Text"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="copy" type="string[8]"
             init="t.label"/>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;

/// A text of eight bytes copied into a field that holds four — refused at the
/// value, never cut.
const RECORD_TEXT_TOO_LONG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_too_long" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_text.scxml" as="Text"/>
  <sce:import kind="event-schema" src="probe_schema_short.scxml" as="Short"/>
  <sce:signature>
    <sce:param name="t" type="record:Text"/>
    <sce:return type="record:Short"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="record:Short">
      <sce:set name="label"
               expr="t.label"/>
    </sce:var>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;

/// A literal of five bytes written to a field that holds four.
const RECORD_TEXT_LITERAL_TOO_LONG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_literal_too_long" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_short.scxml" as="Short"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="record:Short"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="record:Short">
      <sce:set name="label"
               expr="'abcde'"/>
    </sce:var>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;

/// A text field written from an expression rather than a literal or another
/// record's text field — v1 has no concatenation, so the result has no bound
/// the validator can read.
const RECORD_TEXT_FROM_EXPRESSION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_from_expression" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_short.scxml" as="Short"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="record:Short"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="record:Short">
      <sce:set name="label" expr="'a'"/>
    </sce:var>
    <sce:assign target="s.label"
                expr="'a' + 'b'"/>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;

/// A text field written from a choice of two literals, each of which it could be
/// written from: a choice is an operation, and its bound, the larger of its
/// arms', is one v1 does not read (SCE_FORGE.md §4.12, "A string field has one
/// write, one comparison and one loan").
const RECORD_TEXT_FROM_CHOICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_from_choice" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_short.scxml" as="Short"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="record:Short"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="record:Short">
      <sce:set name="label" expr="'a'"/>
    </sce:var>
    <sce:assign target="s.label"
                expr="n === 0 ? 'a' : 'b'"/>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;

/// A record local that leaves a schema field out — refused at its name.
const RECORD_MISSING_FIELD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_missing_field" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="w" type="int64"/>
    <sce:return type="record:Hlc"/>
  </sce:signature>
  <sce:body>
    <sce:var type="record:Hlc"
             name="r">
      <sce:set name="wallTime" expr="w"/>
    </sce:var>
    <sce:return expr="r"/>
  </sce:body>
</scxml>
"#;

/// A `<sce:set>` the schema does not declare — refused at its name.
const RECORD_UNKNOWN_FIELD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_unknown_field" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="w" type="int64"/>
    <sce:return type="record:Hlc"/>
  </sce:signature>
  <sce:body>
    <sce:var name="r" type="record:Hlc">
      <sce:set name="wallTime" expr="w"/>
      <sce:set expr="0"
                 name="counterr"/>
    </sce:var>
    <sce:return expr="r"/>
  </sce:body>
</scxml>
"#;

/// An assignment to a whole record, which v1 updates a field at a time —
/// refused at its target.
const RECORD_WHOLE_ASSIGN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_whole_assign" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="p" type="record:Hlc"/>
    <sce:return type="record:Hlc"/>
  </sce:signature>
  <sce:body>
    <sce:var name="r" type="record:Hlc">
      <sce:set name="wallTime" expr="p.wallTime"/>
      <sce:set name="counter" expr="p.counter"/>
    </sce:var>
    <sce:assign expr="p"
                target="r"/>
    <sce:return expr="r"/>
  </sce:body>
</scxml>
"#;

/// A schema field for field the same as `probe_schema_hlc` but a different
/// document — so a different record type (SCE_FORGE.md §4.12).
const SCHEMA_TWIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_twin" sce:event-name="twin.stamp">
  <datamodel>
    <data id="wallTime" sce:type="int64" sce:direction="in"/>
    <data id="counter" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm with a record parameter, which another algorithm may call
/// with a record of the same schema.
const RECORD_CALLEE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_callee" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="s" type="record:Hlc"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="s.wallTime"/>
  </sce:body>
</scxml>
"#;

/// The record callee called with a record of the same schema, imported
/// under another alias — accepted: a record type is its schema document,
/// not the alias either side names it by.
const RECORD_CALL_SAME_SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_call_same_schema" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Stamp"/>
  <sce:import kind="algorithm" src="probe_record_callee.scxml" as="wall"/>
  <sce:signature>
    <sce:param name="p" type="record:Stamp"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:var name="w" type="int64" init="wall(p)"/>
    <sce:return expr="w"/>
  </sce:body>
</scxml>
"#;

/// The record callee called with a record of the twin schema under the
/// callee's own alias — refused at the argument: the alias matches, the
/// schema does not.
const RECORD_CALL_OTHER_SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_call_other_schema" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_twin.scxml" as="Hlc"/>
  <sce:import kind="algorithm" src="probe_record_callee.scxml" as="wall"/>
  <sce:signature>
    <sce:param name="p" type="record:Hlc"/>
    <sce:return type="int64"/>
  </sce:signature>
  <sce:body>
    <sce:var name="w" type="int64"
             init="wall(p)"/>
    <sce:return expr="w"/>
  </sce:body>
</scxml>
"#;

/// A foreach over the list buffer the body is building that appends to it —
/// refused at its source: a buffer is walked only by a loop that does not
/// append to it, since an append inside the loop would move the end it walks
/// to (SCE_FORGE.md §4.12, byte-buffer-build v2).
///
/// ⚠ Until v2 every foreach over a buffer was refused, at codegen, as a source
/// that is not iterable; the case then held that code.
const BUFFER_FOREACH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_buffer_foreach" version="1.0">
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;int64&gt;" capacity="4"/>
    <sce:append target="out" expr="n"/>
    <sce:foreach item="x"
                 in="out">
      <sce:append target="out" expr="x"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A return of a working list where another return gives back the output —
/// refused at the second return's value: the body returns one buffer, by name,
/// which Rust and C11 write into the caller's destination (SCE_FORGE.md §4.12,
/// byte-buffer-build v2).
const RETURN_OTHER_BUFFER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_return_other_buffer" version="1.0">
  <sce:signature>
    <sce:param name="n" type="int64"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;int64&gt;" capacity="4"/>
    <sce:var name="spare" type="list&lt;int64&gt;" capacity="4"/>
    <sce:if cond="n &gt; 0">
      <sce:return expr="out"/>
    </sce:if>
    <sce:return
        expr="spare"/>
  </sce:body>
</scxml>
"#;

/// A list returned where the body builds none: the parameter it is handed
/// back whole — refused at the return's value: an algorithm that returns a
/// list returns the buffer its body builds, which Rust and C11 write into the
/// caller's destination (SCE_FORGE.md §4.12, byte-buffer-build v2).
const RETURN_UNBUILT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_return_unbuilt" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int64&gt;[64]"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:return
        expr="xs"/>
  </sce:body>
</scxml>
"#;

/// A return of a parameter where another return gives back the output —
/// refused at the second return's value, as a return of a working list is.
const RETURN_BESIDE_OUTPUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_return_beside_output" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int64&gt;[64]"/>
    <sce:param name="n" type="int64"/>
    <sce:return type="list&lt;int64&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;int64&gt;" capacity="4"/>
    <sce:if cond="n &gt; 0">
      <sce:return expr="out"/>
    </sce:if>
    <sce:return
        expr="xs"/>
  </sce:body>
</scxml>
"#;

/// The bytes buffer the body is building, compared as a value — refused at
/// the buffer: it is the algorithm's own storage (C11's result struct,
/// Kotlin's SceByteBuf), read back only by `len` and an index, not a `bytes`
/// value an operator can take (SCE_FORGE.md §4.12).
const BUFFER_AS_VALUE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_buffer_as_value" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="bytes" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes" capacity="4"/>
    <sce:var name="same" type="bool"
             init="out === data"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// The record callee called from a validator — refused at the call: only an
/// algorithm's body calls a record algorithm besides a host.
const RECORD_CALL_FROM_VALIDATOR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="validator" version="1.0">
  <sce:import src="probe_record_callee.scxml" kind="algorithm" as="wall"/>
  <datamodel>
    <data id="raw" sce:type="int64" sce:direction="in"/>
    <data id="valid" sce:type="bool" sce:direction="out"
          sce:plausibility="wall(raw) &gt; 0"/>
  </datamodel>
</scxml>
"#;

/// Two records compared whole — refused at the first: a record is passed
/// whole or read a field at a time, never an operand.
const RECORD_AS_OPERAND: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_as_operand" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_hlc.scxml" as="Hlc"/>
  <sce:signature>
    <sce:param name="p" type="record:Hlc"/>
    <sce:param name="q" type="record:Hlc"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:var name="same" type="bool"
             init="p === q"/>
    <sce:return expr="same"/>
  </sce:body>
</scxml>
"#;

/// A standard schema named by `sce:std/…` here and by a relative path inside
/// the standard callee (`hlc_compare` imports `hlc_timestamp.scxml`) —
/// accepted: both names reach one document, so one record type.
const RECORD_CALL_STD_SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_call_std_schema" version="1.0">
  <sce:import kind="event-schema" src="sce:std/merge/hlc_timestamp.scxml" as="Stamp"/>
  <sce:import kind="algorithm" src="sce:std/merge/hlc_compare.scxml" as="order"/>
  <sce:signature>
    <sce:param name="a" type="record:Stamp"/>
    <sce:param name="b" type="record:Stamp"/>
    <sce:return type="int32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="c" type="int32" init="order(a, b)"/>
    <sce:return expr="c"/>
  </sce:body>
</scxml>
"#;

/// A record with a bounded text field, built from a literal, from another
/// record's text of a smaller or equal bound, updated by a literal, compared
/// both ways, appended to a list and returned — accepted on every backend. `all`
/// states a bound of 3, so the one record made and the three walked are proven
/// within the output's 4.
const RECORD_TEXT_USED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_record_text_used" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_text.scxml" as="Text"/>
  <sce:import kind="event-schema" src="probe_schema_short.scxml" as="Short"/>
  <sce:signature>
    <sce:param name="t" type="record:Text"/>
    <sce:param name="s" type="record:Short"/>
    <sce:param name="all" type="list&lt;record:Text&gt;[3]"/>
    <sce:return type="list&lt;record:Text&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;record:Text&gt;" capacity="4"/>
    <sce:var name="made" type="record:Text">
      <sce:set name="label" expr="s.label"/>
    </sce:var>
    <sce:if cond="made.label === s.label &amp;&amp; made.label !== 'none'">
      <sce:assign target="made.label" expr="t.label"/>
    </sce:if>
    <sce:if cond="t.label !== s.label">
      <sce:assign target="made.label" expr="'none'"/>
    </sce:if>
    <sce:append target="out" expr="made"/>
    <sce:foreach item="e" in="all">
      <sce:append target="out" expr="e"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// The schema of the record an overlay is written into: one text, bounded at 128
/// UTF-8 bytes.
const SCHEMA_TERMS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_terms" sce:event-name="terms.thing">
  <datamodel>
    <data id="name" sce:type="string" sce:max-size="128" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The schema of a proposal whose text may be absent, bounded at 128 bytes where
/// it is present.
const SCHEMA_PROPOSAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_proposal" sce:event-name="proposal.thing">
  <datamodel>
    <data id="name" sce:type="optional&lt;string&gt;" sce:max-size="128" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// [`SCHEMA_PROPOSAL`] with a present text of up to 256 bytes: more than the
/// field of [`SCHEMA_TERMS`] holds.
const SCHEMA_PROPOSAL_LONG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_schema_proposal_long" sce:event-name="proposal.long">
  <datamodel>
    <data id="name" sce:type="optional&lt;string&gt;" sce:max-size="256" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm that overlays a proposal on held terms: the text of the terms is
/// copied, and the proposal's text written over it where a test proves it
/// present (SCE_FORGE.md §4.12, docs/adr/0055). `{proposal}` names the schema of
/// the proposal and `{write}` is the statement that writes it.
fn overlay(name: &str, proposal: &str, write: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="probe_schema_terms.scxml" as="Terms"/>
  <sce:import kind="event-schema" src="{proposal}" as="Proposal"/>
  <sce:signature>
    <sce:param name="held" type="record:Terms"/>
    <sce:param name="proposal" type="record:Proposal"/>
    <sce:return type="record:Terms"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="record:Terms">
      <sce:set name="name" expr="held.name"/>
    </sce:var>
    {write}
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// The write of the overlay: the present value of the proposal's text, under the
/// test that proves it present.
const OVERLAY_PROVEN: &str = r#"<sce:if cond="proposal.name !== null">
      <sce:assign target="out.name" expr="proposal.name.value"/>
    </sce:if>"#;

/// A statechart that holds terms and a proposal whose text is absent, and hands
/// both to the overlay: the route the Interpreter lowers an algorithm by.
const OVERLAY_MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_record_text_overlay_machine">
  <sce:import kind="event-schema" src="probe_schema_terms.scxml" as="Terms"/>
  <sce:import kind="event-schema" src="probe_schema_proposal.scxml" as="Proposal"/>
  <sce:import kind="algorithm" src="probe_record_text_overlay.scxml" as="Overlay"/>
  <datamodel>
    <data id="held" sce:type="record:Terms">
      <sce:set name="name" expr="'held'"/>
    </data>
    <data id="proposal" sce:type="record:Proposal">
      <sce:set name="name" expr="null"/>
    </data>
  </datamodel>
  <state id="open">
    <transition event="overlay" type="internal">
      <assign location="held" expr="Overlay(held, proposal)"/>
    </transition>
  </state>
</scxml>
"#;

/// The overlay documents, written into the fixture directory beside [`SUPPORT`]:
/// the accepted overlay, its machine, and the three writes the rule refuses — the
/// present value where no test proves it, the present value of a text longer
/// than the field it lands in, and the text that may be absent written whole.
fn overlay_documents() -> Vec<(&'static str, String)> {
    vec![
        ("probe_schema_terms.scxml", SCHEMA_TERMS.to_string()),
        ("probe_schema_proposal.scxml", SCHEMA_PROPOSAL.to_string()),
        (
            "probe_schema_proposal_long.scxml",
            SCHEMA_PROPOSAL_LONG.to_string(),
        ),
        (
            "probe_record_text_overlay.scxml",
            overlay(
                "probe_record_text_overlay",
                "probe_schema_proposal.scxml",
                OVERLAY_PROVEN,
            ),
        ),
        (
            "probe_record_text_overlay_machine.scxml",
            OVERLAY_MACHINE.to_string(),
        ),
        (
            "probe_record_text_overlay_unproven.scxml",
            overlay(
                "probe_record_text_overlay_unproven",
                "probe_schema_proposal.scxml",
                r#"<sce:assign target="out.name" expr="proposal.name.value"/>"#,
            ),
        ),
        (
            "probe_record_text_overlay_too_long.scxml",
            overlay(
                "probe_record_text_overlay_too_long",
                "probe_schema_proposal_long.scxml",
                OVERLAY_PROVEN,
            ),
        ),
        (
            "probe_record_text_overlay_whole.scxml",
            overlay(
                "probe_record_text_overlay_whole",
                "probe_schema_proposal.scxml",
                r#"<sce:assign target="out.name" expr="proposal.name"/>"#,
            ),
        ),
    ]
}

const SUPPORT: &[(&str, &str)] = &[
    ("probe_record_text_used.scxml", RECORD_TEXT_USED),
    ("probe_list_callee.scxml", LIST_CALLEE),
    ("probe_schema_hlc.scxml", SCHEMA_HLC),
    ("probe_schema_blob.scxml", SCHEMA_BLOB),
    ("probe_schema_text.scxml", SCHEMA_TEXT),
    ("probe_schema_short.scxml", SCHEMA_SHORT),
    ("probe_schema_twin.scxml", SCHEMA_TWIN),
    ("probe_record_callee.scxml", RECORD_CALLEE),
    (
        "probe_record_call_same_schema.scxml",
        RECORD_CALL_SAME_SCHEMA,
    ),
    ("probe_record_call_std_schema.scxml", RECORD_CALL_STD_SCHEMA),
];

/// A loop whose item is a word ECMAScript reserves, the item on a row of its
/// own: the item is a local of the function the Interpreter runs the algorithm
/// as, and is refused where the document is read, as a variable of that name
/// is (docs/adr/0213, step 5d).
const LOOP_ITEM_KEYWORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_loop_item_keyword" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[64]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="total" type="uint8" init="0"/>
    <sce:foreach in="xs"
                 item="debugger">
      <sce:assign target="total" expr="total + 1"/>
    </sce:foreach>
    <sce:return expr="total"/>
  </sce:body>
</scxml>
"#;

/// A walk over a map whose key is a word Rust reserves, the key on a row of
/// its own: the key is a local of every backend's function, spelled as a
/// variable of the algorithm is.
const LOOP_KEY_KEYWORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_loop_key_keyword" version="1.0">
  <sce:signature>
    <sce:param name="m" type="map&lt;uint32, uint32&gt;[64]" inout="true"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="last" type="uint32" init="0"/>
    <sce:foreach in="m" item="v"
                 key="match">
      <sce:assign target="last" expr="v"/>
    </sce:foreach>
    <sce:return expr="last"/>
  </sce:body>
</scxml>
"#;

const CASES: &[Case] = &[
    Case {
        file: "probe_lvalue.scxml",
        document: LVALUE,
        code: "algorithm/lvalue-unsupported",
        line: 11,
        col: 27,
        actual: Some("data"),
    },
    Case {
        file: "probe_scalar_capacity.scxml",
        document: SCALAR_CAPACITY,
        code: "validation/attribute-rule-violated",
        line: 9,
        col: 14,
        actual: Some("4"),
    },
    Case {
        file: "probe_return_without_cap.scxml",
        document: RETURN_WITHOUT_CAP,
        code: "validation/missing-attribute",
        line: 5,
        col: 5,
        actual: None,
    },
    Case {
        file: "probe_scalar_return_cap.scxml",
        document: SCALAR_RETURN_CAP,
        code: "validation/attribute-rule-violated",
        line: 6,
        col: 17,
        actual: Some("8"),
    },
    Case {
        file: "probe_buffer_without_cap.scxml",
        document: BUFFER_WITHOUT_CAP,
        code: "validation/missing-attribute",
        line: 8,
        col: 5,
        actual: None,
    },
    Case {
        file: "probe_capacity_mismatch.scxml",
        document: CAPACITY_MISMATCH,
        code: "validation/invalid-attribute",
        line: 9,
        col: 24,
        actual: Some("8"),
    },
    Case {
        file: "probe_capacity_overflow.scxml",
        document: CAPACITY_OVERFLOW,
        code: "validation/attribute-rule-violated",
        line: 9,
        col: 14,
        actual: Some("4294967296"),
    },
    Case {
        file: "probe_max_iter_overflow.scxml",
        document: MAX_ITER_OVERFLOW,
        code: "validation/attribute-rule-violated",
        line: 10,
        col: 16,
        actual: Some("4294967296"),
    },
    Case {
        file: "probe_max_iter_subtracted.scxml",
        document: MAX_ITER_SUBTRACTED,
        code: "validation/attribute-rule-violated",
        line: 10,
        col: 16,
        actual: Some("merge_values=512 - 1"),
    },
    Case {
        file: "probe_while_unbounded.scxml",
        document: WHILE_UNBOUNDED,
        code: "algorithm/while-unbounded",
        line: 10,
        col: 16,
        actual: Some("x !== data"),
    },
    Case {
        file: "probe_param_unbounded.scxml",
        document: PARAM_UNBOUNDED,
        code: "algorithm/param-unbounded",
        line: 5,
        col: 16,
        actual: Some("bytes"),
    },
    Case {
        file: "probe_helper_cap.scxml",
        document: HELPER_CAP,
        code: "validation/attribute-rule-violated",
        line: 6,
        col: 17,
        actual: Some("8"),
    },
    Case {
        file: "probe_extra_buffer.scxml",
        document: EXTRA_BUFFER,
        code: "validation/incompatible-attributes",
        line: 10,
        col: 20,
        actual: None,
    },
    Case {
        file: "probe_buffer_not_returned.scxml",
        document: BUFFER_NOT_RETURNED,
        code: "validation/incompatible-attributes",
        line: 9,
        col: 20,
        actual: None,
    },
    Case {
        file: "probe_return_working_list.scxml",
        document: RETURN_WORKING_LIST,
        code: "validation/incompatible-attributes",
        line: 11,
        col: 15,
        actual: None,
    },
    Case {
        file: "probe_record_list_index.scxml",
        document: RECORD_LIST_INDEX,
        code: "expression/unsupported-construct",
        line: 10,
        col: 15,
        actual: Some("xs[0]"),
    },
    Case {
        file: "probe_foreach_item_assign.scxml",
        document: FOREACH_ITEM_ASSIGN,
        code: "algorithm/lvalue-unsupported",
        line: 10,
        col: 27,
        actual: Some("x"),
    },
    Case {
        file: "probe_record_list_append_value.scxml",
        document: RECORD_LIST_APPEND_VALUE,
        code: "expression/unsupported-construct",
        line: 12,
        col: 25,
        actual: Some("x.wallTime"),
    },
    Case {
        file: "probe_list_of_string.scxml",
        document: LIST_OF_STRING,
        code: "validation/attribute-rule-violated",
        line: 6,
        col: 17,
        actual: Some("list&lt;string&gt;"),
    },
    Case {
        file: "probe_list_elem_mismatch.scxml",
        document: LIST_ELEM_MISMATCH,
        code: "validation/incompatible-attributes",
        line: 9,
        col: 20,
        actual: None,
    },
    Case {
        file: "probe_list_test_vector.scxml",
        document: LIST_TEST_VECTOR,
        code: "validation/attribute-rule-violated",
        line: 12,
        col: 20,
        actual: Some("1"),
    },
    Case {
        file: "probe_list_call_by_alias.scxml",
        document: LIST_CALL_BY_ALIAS,
        code: "expression/unsupported-construct",
        line: 10,
        col: 23,
        actual: Some("days"),
    },
    Case {
        file: "probe_list_call_by_name.scxml",
        document: LIST_CALL_BY_NAME,
        code: "expression/unsupported-construct",
        line: 10,
        col: 23,
        actual: Some("days.probe_list_callee"),
    },
    Case {
        file: "probe_list_call_in_expression.scxml",
        document: LIST_CALL_IN_EXPRESSION,
        code: "expression/unsupported-construct",
        line: 10,
        col: 24,
        actual: Some("days"),
    },
    Case {
        file: "probe_list_call_from_validator.scxml",
        document: LIST_CALL_FROM_VALIDATOR,
        code: "expression/unsupported-construct",
        line: 7,
        col: 29,
        actual: Some("days"),
    },
    // A record's text that states no bound: the schema is refused where it is
    // read, at the field's type (docs/adr/0086, section 1.4).
    Case {
        file: "probe_schema_named.scxml",
        document: SCHEMA_NAMED,
        code: "validation/attribute-rule-violated",
        line: 4,
        col: 22,
        actual: Some("string"),
    },
    Case {
        file: "probe_record_bytes_field.scxml",
        document: RECORD_BYTES_FIELD,
        code: "validation/attribute-rule-violated",
        line: 6,
        col: 22,
        actual: Some("record:Blob"),
    },
    Case {
        file: "probe_record_text_as_value.scxml",
        document: RECORD_TEXT_AS_VALUE,
        code: "expression/unsupported-construct",
        line: 10,
        col: 20,
        actual: Some("t.label"),
    },
    Case {
        file: "probe_record_text_too_long.scxml",
        document: RECORD_TEXT_TOO_LONG,
        code: "expression/type-mismatch",
        line: 12,
        col: 22,
        actual: Some("t.label"),
    },
    Case {
        file: "probe_record_text_literal_too_long.scxml",
        document: RECORD_TEXT_LITERAL_TOO_LONG,
        code: "expression/type-mismatch",
        line: 11,
        col: 22,
        actual: Some("'abcde'"),
    },
    Case {
        file: "probe_record_text_from_expression.scxml",
        document: RECORD_TEXT_FROM_EXPRESSION,
        code: "expression/unsupported-construct",
        line: 13,
        col: 23,
        actual: Some("'a' + 'b'"),
    },
    Case {
        file: "probe_record_text_from_choice.scxml",
        document: RECORD_TEXT_FROM_CHOICE,
        code: "expression/unsupported-construct",
        line: 13,
        col: 17,
        actual: Some("n === 0 ? 'a' : 'b'"),
    },
    Case {
        file: "probe_record_missing_field.scxml",
        document: RECORD_MISSING_FIELD,
        code: "validation/attribute-rule-violated",
        line: 10,
        col: 20,
        actual: Some("r"),
    },
    Case {
        file: "probe_record_unknown_field.scxml",
        document: RECORD_UNKNOWN_FIELD,
        code: "validation/attribute-rule-violated",
        line: 12,
        col: 24,
        actual: Some("counterr"),
    },
    Case {
        file: "probe_record_whole_assign.scxml",
        document: RECORD_WHOLE_ASSIGN,
        code: "expression/unsupported-construct",
        line: 14,
        col: 25,
        actual: Some("r"),
    },
    Case {
        file: "probe_record_call_other_schema.scxml",
        document: RECORD_CALL_OTHER_SCHEMA,
        code: "expression/type-mismatch",
        line: 11,
        col: 25,
        actual: Some("p"),
    },
    Case {
        file: "probe_record_call_from_validator.scxml",
        document: RECORD_CALL_FROM_VALIDATOR,
        code: "expression/unsupported-construct",
        line: 7,
        col: 29,
        actual: Some("wall"),
    },
    Case {
        file: "probe_buffer_as_value.scxml",
        document: BUFFER_AS_VALUE,
        code: "expression/unsupported-construct",
        line: 10,
        col: 20,
        actual: Some("out"),
    },
    Case {
        file: "probe_buffer_foreach.scxml",
        document: BUFFER_FOREACH,
        code: "validation/incompatible-attributes",
        line: 11,
        col: 22,
        actual: None,
    },
    Case {
        file: "probe_return_other_buffer.scxml",
        document: RETURN_OTHER_BUFFER,
        code: "validation/incompatible-attributes",
        line: 14,
        col: 15,
        actual: None,
    },
    Case {
        file: "probe_return_unbuilt.scxml",
        document: RETURN_UNBUILT,
        code: "validation/incompatible-attributes",
        line: 9,
        col: 15,
        actual: None,
    },
    Case {
        file: "probe_return_beside_output.scxml",
        document: RETURN_BESIDE_OUTPUT,
        code: "validation/incompatible-attributes",
        line: 14,
        col: 15,
        actual: None,
    },
    Case {
        file: "probe_record_as_operand.scxml",
        document: RECORD_AS_OPERAND,
        code: "expression/unsupported-construct",
        line: 11,
        col: 20,
        actual: Some("p"),
    },
    Case {
        file: "probe_loop_item_keyword.scxml",
        document: LOOP_ITEM_KEYWORD,
        code: "validation/reserved-code-identifier",
        line: 10,
        col: 18,
        actual: Some("debugger"),
    },
    Case {
        file: "probe_loop_key_keyword.scxml",
        document: LOOP_KEY_KEYWORD,
        code: "validation/reserved-code-identifier",
        line: 10,
        col: 18,
        actual: Some("match"),
    },
];

/// Every case, and every document a case imports, written into one
/// directory.
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for case in CASES {
        std::fs::write(dir.path().join(case.file), case.document).expect("write case");
    }
    for (file, document) in SUPPORT {
        std::fs::write(dir.path().join(file), document).expect("write support document");
    }
    for (file, document) in overlay_documents() {
        std::fs::write(dir.path().join(file), document).expect("write an overlay document");
    }
    dir
}

/// The document every call case imports is accepted on its own — the
/// refusal is of the call, not of a list-returning algorithm.
#[test]
fn a_list_returning_algorithm_is_accepted_for_a_host() {
    let dir = fixture();
    let output = Command::new(codegen_bin())
        .current_dir(dir.path())
        .args([
            "--error-format=json",
            "check",
            "probe_list_callee.scxml",
            "-l",
            "rust",
        ])
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// An algorithm's call of a record algorithm with a record of the callee's
/// own schema is accepted on every backend — the call the record-slot
/// refusals above are the other side of (SCE_FORGE.md §4.12). The schema is
/// the same DOCUMENT under another alias, and then a standard schema reached
/// by `sce:std/…` on one side and a relative path on the other.
#[test]
fn a_record_algorithm_is_callable_from_an_algorithm_of_the_same_schema() {
    let dir = fixture();
    for file in [
        "probe_record_call_same_schema.scxml",
        "probe_record_call_std_schema.scxml",
    ] {
        for language in emitting(ForgeKind::Algorithm).map(|language| language.canonical_name()) {
            let output = Command::new(codegen_bin())
                .current_dir(dir.path())
                .args([
                    "--error-format=json",
                    "check",
                    file,
                    "-l",
                    language,
                    // Go names every import by module path (ignored elsewhere).
                    "--go-module-prefix",
                    "example.com/probe",
                ])
                .output()
                .expect("run sce-codegen");
            assert!(
                output.status.success(),
                "{file} {language}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

/// A record whose `string` field the schema bounds is accepted on every
/// backend, and a copy into a field of the same or a larger bound is the only
/// copy that is (SCE_FORGE.md §4.12).
#[test]
fn a_record_with_bounded_text_is_accepted_on_every_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm).map(|language| language.canonical_name()) {
        let output = Command::new(codegen_bin())
            .current_dir(dir.path())
            .args([
                "--error-format=json",
                "check",
                "probe_record_text_used.scxml",
                "-l",
                language,
                "--go-module-prefix",
                "example.com/probe",
            ])
            .output()
            .expect("run sce-codegen");
        assert!(
            output.status.success(),
            "{language}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// A choice of two texts written to a record's text field is refused on every
/// backend that generates algorithms, at the field, by the rule that names the
/// two values a record's text is written from (SCE_FORGE.md §4.12): one judge
/// serves them all. Turns red where `judge_text_write`
/// (`sce-build/crates/emit/src/forge/generator.rs`) takes a choice of literals as a value it
/// can bound.
#[test]
fn a_choice_of_texts_is_no_write_of_a_records_text_on_any_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm).map(|language| language.canonical_name()) {
        let output = Command::new(codegen_bin())
            .current_dir(dir.path())
            .args([
                "--error-format=json",
                "check",
                "probe_record_text_from_choice.scxml",
                "-l",
                language,
                "--go-module-prefix",
                "example.com/probe",
            ])
            .output()
            .expect("run sce-codegen");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{language}: accepted the choice");
        let record: serde_json::Value = stderr
            .lines()
            .find(|line| !line.trim().is_empty())
            .and_then(|line| serde_json::from_str(line).ok())
            .unwrap_or_else(|| panic!("{language}: no record:\n{stderr}"));
        assert_eq!(
            record["code"], "expression/unsupported-construct",
            "{language}: {record}"
        );
        assert!(
            stderr.contains("written to the string field `label`")
                && stderr.contains("from a string literal, from the string field of a record"),
            "{language}: {stderr}"
        );
    }
}

/// `sce-codegen <args…> <file> -l <language>` in the fixture directory `dir`, with
/// JSON diagnostics, and Go's module prefix where the language is Go: `(exit_ok,
/// stderr)`.
fn codegen_for(dir: &Path, args: &[&str], file: &str, language: Language) -> (bool, String) {
    let mut command = Command::new(codegen_bin());
    command
        .current_dir(dir)
        .arg("--error-format=json")
        .args(args)
        .args([file, "-l", language.canonical_name()]);
    if language == Language::Go {
        command.args(["--go-module-prefix", "example.com/probe"]);
    }
    let output = command.output().expect("run sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The text of every file under `dir`, at any depth.
fn written_under(dir: &Path) -> String {
    let mut written = String::new();
    for entry in std::fs::read_dir(dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            written.push_str(&written_under(&path));
        } else {
            written.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            written.push('\n');
        }
    }
    written
}

/// The read of the proposal's present text each backend writes the overlay
/// with, widened into the field of the terms as a text field is: Rust borrows
/// the bounded text through the runtime's proven read, C11 reads the buffer the
/// optional struct holds in the record its caller lends by a pointer, C++ the
/// text its `std::optional` holds, Go the value `Proven()` answers, Kotlin the
/// runtime's `SceOptional.proven`. Python reads the `str` itself, as it reads
/// the bare field, so no spelling tells the two apart there.
fn present_read(language: Language) -> Option<&'static str> {
    match language {
        Language::Rust => {
            Some("::widened(sce_forge_runtime::optional::proven_ref(&proposal.name))")
        }
        Language::C11 => Some("= (*proposal).name.value.data;"),
        Language::Cpp => Some("OwnedText<128, ::SCE::Forge::Inline>(*proposal.name)"),
        Language::Go => Some("proposal.Name.Proven()"),
        Language::Kotlin => Some("com.sce.forge.runtime.SceOptional.proven(proposal.name)"),
        Language::Python | Language::Swift => None,
    }
}

/// The present value of a record's `optional<string>` field, read where a test
/// proves it present, is written to a record's `string` field on every backend
/// that generates algorithms, by the backend's proven read widened as the bare
/// field is (SCE_FORGE.md §4.12). Turns red where `text_field_read`
/// (`sce-build/crates/emit/src/forge/generator.rs`) takes `proposal.name.value` for no text
/// field of a record, which refuses the write with the shape rule, or where
/// `lower_text_write` spells the present value as the bare field it may be absent
/// in.
#[test]
fn a_proven_optional_text_is_written_to_a_records_text_on_every_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm) {
        let name = language.canonical_name();
        let (ok, stderr) = codegen_for(
            dir.path(),
            &["check"],
            "probe_record_text_overlay.scxml",
            language,
        );
        assert!(ok, "{name}: the overlay is refused:\n{stderr}");
        let out = tempfile::tempdir().expect("tempdir");
        let out_dir = out.path().to_str().expect("a UTF-8 path");
        let (ok, stderr) = codegen_for(
            dir.path(),
            &["generate", "-o", out_dir],
            "probe_record_text_overlay.scxml",
            language,
        );
        assert!(ok, "{name}: the overlay is not generated:\n{stderr}");
        if let Some(read) = present_read(language) {
            let written = written_under(out.path());
            assert!(
                written.contains(read),
                "{name}: the overlay reads the present text as `{read}`:\n{written}"
            );
        }
    }
}

/// The Interpreter's lowering writes the present value as it writes a record's
/// text field, held to the bound of the field it lands in, from the same judge
/// (`judge_text_write`). Turns red where `text_field_read` takes
/// `proposal.name.value` for no text field of a record.
#[test]
fn the_interpreter_writes_a_proven_optional_text_to_a_records_text() {
    let dir = fixture();
    let out = tempfile::tempdir().expect("tempdir");
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent");
    let output = Command::new(codegen_bin())
        .current_dir(dir.path())
        .arg("--workspace-root")
        .arg(workspace)
        .arg("lower")
        .arg(dir.path().join("probe_record_text_overlay_machine.scxml"))
        .arg("-o")
        .arg(out.path())
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "lower must accept the machine:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The script engine is handed the attributes as a reader decodes them: the
    // document writes `'` as `&apos;`.
    let lowered = written_under(out.path()).replace("&apos;", "'");
    for needle in [
        "$SceStatic.bounded(held['name'], 128)",
        "$SceStatic.bounded(proposal['name'], 128)",
    ] {
        assert!(
            lowered.contains(needle),
            "the lowered overlay holds `{needle}`:\n{lowered}"
        );
    }
}

/// The first JSON record `sce-codegen check` prints for `file` on `language`,
/// which must refuse it.
fn refused_on(dir: &Path, file: &str, language: Language) -> (serde_json::Value, String) {
    let (ok, stderr) = codegen_for(dir, &["check"], file, language);
    let language = language.canonical_name();
    assert!(!ok, "{language}: accepted {file}");
    let record = stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| serde_json::from_str(line).ok())
        .unwrap_or_else(|| panic!("{language}: no record for {file}:\n{stderr}"));
    (record, stderr)
}

/// What a loop binds is refused alike on every backend that generates
/// algorithms, under the one code and naming the one language, as a variable
/// of the algorithm of that name is: the item `debugger` for the Interpreter's
/// ECMAScript and the key `match` for Rust (docs/adr/0213, step 5d). Before,
/// no rule of the document asked it, and each backend answered for itself
/// where it generated. Turns red where `SCE_IDENTIFIER_ATTRIBUTES`
/// (`sce-build/src/scxml_identifier.rs`) drops its `foreach` rows.
#[test]
fn a_name_a_loop_binds_is_refused_alike_on_every_backend() {
    let dir = fixture();
    for (file, word, reserving) in [
        ("probe_loop_item_keyword.scxml", "debugger", "ecmascript"),
        ("probe_loop_key_keyword.scxml", "match", "rust"),
    ] {
        for language in emitting(ForgeKind::Algorithm) {
            let (record, stderr) = refused_on(dir.path(), file, language);
            let language = language.canonical_name();
            assert_eq!(
                record["code"], "validation/reserved-code-identifier",
                "{language}: {record}"
            );
            assert_eq!(record["actual"], word, "{language}: {record}");
            assert!(
                stderr.contains(&format!("'{word}' is a reserved word in {reserving}")),
                "{language}: {stderr}"
            );
        }
    }
}

/// The present value is written only where a test proves it present: without
/// the test, the narrowing refuses the read on every backend, with its own code
/// and repair, before any backend lowers the write. Turns red where
/// `judge_text_write` is made to admit the read on its own, or where the
/// narrowing (`crate::forge::narrowing::check_algorithm`) stops judging a value
/// written to a record's field.
#[test]
fn an_unproven_optional_text_is_no_write_of_a_records_text_on_any_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm) {
        let (record, stderr) = refused_on(
            dir.path(),
            "probe_record_text_overlay_unproven.scxml",
            language,
        );
        let language = language.canonical_name();
        assert_eq!(
            record["code"], "expression/optional-read-unproven",
            "{language}: {record}"
        );
        assert!(
            stderr.contains("`proposal.name !== null`"),
            "{language}: {stderr}"
        );
    }
}

/// The present value of a text of up to 256 bytes is refused where it is written
/// to a field of 128, at the value, as a copy of a longer string field is. Turns
/// red where `judge_text_write` reads the bound of the present value from
/// anything but its field's `sce:max-size`.
#[test]
fn a_longer_optional_text_is_no_write_of_a_shorter_records_text_on_any_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm) {
        let (record, stderr) = refused_on(
            dir.path(),
            "probe_record_text_overlay_too_long.scxml",
            language,
        );
        let language = language.canonical_name();
        assert_eq!(
            record["code"], "expression/type-mismatch",
            "{language}: {record}"
        );
        assert!(
            stderr.contains(
                "the present value of the optional<string> field `name` of up to 256 bytes"
            ),
            "{language}: {stderr}"
        );
    }
}

/// A text that may be absent is no text a record's `string` field takes whole: it
/// is refused as a value that may be absent where a `string` is expected, and
/// only its present value is written. Turns red where the narrowing admits an
/// optional value in a slot of its present type.
#[test]
fn an_optional_text_written_whole_is_no_write_of_a_records_text_on_any_backend() {
    let dir = fixture();
    for language in emitting(ForgeKind::Algorithm) {
        let (record, stderr) = refused_on(
            dir.path(),
            "probe_record_text_overlay_whole.scxml",
            language,
        );
        let language = language.canonical_name();
        assert_eq!(
            record["code"], "expression/type-mismatch",
            "{language}: {record}"
        );
        assert!(stderr.contains("optional"), "{language}: {stderr}");
    }
}

/// The one record `sce-codegen check` prints for `file` in JSON mode, or why
/// there is not exactly one. The rules are judged before any backend is
/// chosen, so one backend asks for all of them.
fn refusal(dir: &Path, file: &str) -> Result<serde_json::Value, String> {
    let output = Command::new(codegen_bin())
        .current_dir(dir)
        .args(["--error-format=json", "check", file, "-l", "rust"])
        .output()
        .expect("run sce-codegen");
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(format!("accepted the document; stderr: {stderr}"));
    }
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    match lines.as_slice() {
        [one] => serde_json::from_str(one).map_err(|e| format!("{e}: {stderr}")),
        _ => Err(format!("expected one record:\n{stderr}")),
    }
}

/// The column the record stands at for `case` (SCE_ERROR_CONTRACT.md §2.2):
/// where `actual` begins in the attribute that starts at `case.col` — its
/// value when the value holds it, else its name — or `case.col` itself when
/// the record reports nothing.
fn expected_col(case: &Case) -> u64 {
    let Some(actual) = case.actual else {
        return case.col;
    };
    let row = case
        .document
        .lines()
        .nth(case.line as usize - 1)
        .expect("the case's row is in its document");
    let from: String = row.chars().skip(case.col as usize - 1).collect();
    let offset = from
        .find(&format!("\"{actual}"))
        .map(|quote| quote + 1)
        .or_else(|| from.find(actual))
        .expect("the attribute at the case's column holds its actual");
    case.col + from[..offset].chars().count() as u64
}

/// What is wrong with `record` as the refusal of `case`, if anything.
fn mismatches(case: &Case, record: &serde_json::Value) -> Vec<String> {
    let mut wrong = Vec::new();
    let expect = [
        ("code", record["code"].clone(), serde_json::json!(case.code)),
        (
            "location.line",
            record["location"]["line"].clone(),
            serde_json::json!(case.line),
        ),
        (
            "location.col",
            record["location"]["col"].clone(),
            serde_json::json!(expected_col(case)),
        ),
        (
            "actual",
            record["actual"].clone(),
            serde_json::json!(case.actual),
        ),
    ];
    for (field, got, want) in expect {
        if got != want {
            wrong.push(format!("{field} = {got}, want {want}"));
        }
    }
    // §3.1.1, read off the document rather than off the fixture's claim.
    if let Some(why) = common::wire_site::record_misplaced(record, case.document) {
        wrong.push(format!(
            "actual {} cannot be found: {why}",
            record["actual"]
        ));
    }
    wrong
}

#[test]
fn each_rule_names_the_row_and_column_of_its_attribute() {
    let dir = fixture();
    let mut failures = Vec::new();
    for case in CASES {
        let wrong = match refusal(dir.path(), case.file) {
            Ok(record) => mismatches(case, &record),
            Err(why) => vec![why],
        };
        if !wrong.is_empty() {
            failures.push(format!("{}: {}", case.file, wrong.join("; ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} refusals are not placed at their attribute:\n{}",
        failures.len(),
        CASES.len(),
        failures.join("\n")
    );
}

/// The library facade places each refusal as the CLI does: on the attribute's
/// row, where its `actual` begins ([`expected_col`]).
#[test]
fn the_library_route_places_each_refusal_as_the_cli_does() {
    let dir = fixture();
    let mut failures = Vec::new();
    for case in CASES {
        match sce_build::compile_forge_file(
            &dir.path().join(case.file),
            Language::Rust,
            &[],
            &ForgeCompileOptions::default(),
        ) {
            Ok(_) => failures.push(format!("{}: accepted", case.file)),
            Err(err) => {
                let at = (err.location.line, err.location.col);
                let want = (Some(case.line as u32), Some(expected_col(case) as u32));
                if at != want {
                    failures.push(format!("{}: at {at:?}, want {want:?}: {err}", case.file));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
