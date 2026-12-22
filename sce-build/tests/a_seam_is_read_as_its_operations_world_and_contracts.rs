// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A seam is read as its operations, its abstract state, its world and their
//! contracts, and refused by the rule it breaks (docs/adr/0170, D1 and the
//! amendment of order step 2).
//!
//! # What is held
//!
//! - The standard library's `link_tx`, the example the decision writes, is
//!   accepted by `check` and named a seam on its manifest, and a backend that
//!   does not generate a seam, named on the command line, refuses it by name.
//! - Each rule the reader holds a document to alone is refused with its own
//!   code: a type that is not one of the bounded types of a seam
//!   (`validation/seam-type-unbounded`, exit 3), a name a scope holds already
//!   (`validation/seam-name-taken`), a declared failure on a result that is no
//!   enumeration (`validation/seam-outcome-undeclared`), and the shapes every
//!   kind refuses (a missing or a malformed attribute, a second element of
//!   one, a seam of no operation).
//! - Each rule that needs the imported enumerations is refused where they are
//!   read: a failure no variant of its result, an init whose result leaves
//!   other than one success (`validation/seam-init-success`), an initial
//!   variant its enumeration does not declare.
//! - Each contract is one expression of the one language, typed in its scope:
//!   `old(e)` in a postcondition alone, of one argument, never nested and
//!   never of `result`; no text or byte string constant and no reading of
//!   one byte in a seam's contract; a condition that is a truth value; and
//!   no name its scope does not hold.
//! - An algorithm's `<sce:ensure>` is typed in the scope of its parameters
//!   and `result`, and reads back from its pseudocode rendering.
//! - A seam above another reads the seam below as world state, a field the
//!   seam below does not declare is no member of it, and seams below one
//!   another in a cycle are refused (`validation/seam-below-cycle`).
//! - A frame names whole fields of its element's scope, each once
//!   (docs/adr/0170, the amendment that states the frame, item 4): a name no
//!   field of the scope (`validation/seam-modifies-undeclared`), what is no
//!   field (`validation/seam-modifies-not-a-field`) and a field listed twice
//!   (`validation/seam-modifies-repeated`) are each refused, and the frame
//!   each declaration states is read into the model.
//! - An operation answers a record (docs/adr/0170, D1, "a record of both";
//!   the amendment in order step 5) its postcondition reads field by field: a
//!   record anywhere else, one no import names, a field that is no scalar of a
//!   seam, a field of an enumeration the seam does not import by the record's
//!   alias, and a field the record does not declare are each refused.
//! - A value that may be absent and a list of a count (docs/adr/0170, the
//!   amendment for a value that may be absent) are read at every place a seam
//!   writes a type but a function of the world, each with the literal it
//!   starts at, and a contract reads them by the words a statechart does; a
//!   list of a least count, a value that may be absent of what is no scalar,
//!   an initial value that is none of the type, and the value of one read
//!   where the clause has not proven it present are each refused.
//!
//! - An operation that waits (docs/adr/0243, D1) is read with `waits`, and
//!   its seam's world holds the handle `call` its body is handed; a value of
//!   `waits` spelled other than `true` or `false`, a handle or a world call the seam names
//!   `call`, and a seam below of an operation that waits are each refused.
//! - An operation that pulls (docs/adr/0243, D2) is read with its page, and
//!   each rule of a pull is refused at the operation with why: it waits,
//!   answers the library's `pulled`, takes the cursor of that record's bound
//!   first, and names the records of its page once each, each imported.
//!
//! Every document is run through the binary an author's goes through, with
//! no backend named: the rules are judged before a backend is chosen, and a
//! backend that does not generate a seam records its refusal and does not
//! fail the check.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::forge::model::{ForgeDocument, SeamType};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::unpseudo;
use sce_build::forge::value_type::{Bound, TypeOf};
use sce_build::limits::Limits;
use sce_build::DocumentLabel;

fn codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen --error-format=json check <file> <extra>`, run in `dir`.
fn check(dir: &Path, file: &str, extra: &[&str]) -> Output {
    Command::new(codegen_bin())
        .current_dir(dir)
        .args(["--error-format=json", "check", file])
        .args(extra)
        .output()
        .expect("run sce-codegen")
}

/// A seam named `name` whose root holds `body`, importing the two standard
/// enumerations every case may name: `tx_result` (`sent`, `dropped`) and
/// `init_outcome` (`ready`, `refused`). An import a document does not
/// name is dropped, never refused.
fn seam(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="{name}">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
{body}
</scxml>
"#
    )
}

/// One operation of a byte string and an enumeration's result, and nothing
/// else: the whole of a pure seam, a function of its arguments.
const PLAIN_OPERATION: &str = r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
  </sce:operation>"#;

/// One document and the refusal it earns.
struct Case {
    name: &'static str,
    body: &'static str,
    code: &'static str,
    exit: i32,
}

/// Every refusal of a seam, each by the rule it breaks.
const CASES: &[Case] = &[
    // The bounded types (amendment of order step 2, item 2).
    Case {
        name: "unbounded_bytes",
        body: r#"  <sce:operation name="tx">
    <sce:param name="frame" type="bytes"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "unbounded_text_field",
        body: r#"  <sce:state>
    <sce:field name="label" type="string" initial=""/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "list_of_texts",
        body: r#"  <sce:operation name="tx">
    <sce:param name="labels" type="list&lt;string[8]&gt;[2..2]"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    // A value that may be absent and a list of a count (the amendment for a
    // value that may be absent, items 1 and 3).
    Case {
        name: "list_of_a_least_count",
        body: r#"  <sce:operation name="tx">
    <sce:param name="frames" type="list&lt;uint8&gt;[2..8]"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "list_of_lists",
        body: r#"  <sce:operation name="tx">
    <sce:param name="rows" type="list&lt;list&lt;uint8&gt;[2]&gt;[2]"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "optional_float",
        body: r#"  <sce:operation name="tx">
    <sce:param name="ratio" type="optional&lt;float64&gt;"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "optional_in_a_function",
        body: r#"  <sce:world>
    <sce:function name="known" result="bool">
      <sce:param name="age" type="optional&lt;uint8&gt;"/>
    </sce:function>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "list_in_a_function",
        body: r#"  <sce:world>
    <sce:function name="sum" result="uint8">
      <sce:param name="codes" type="list&lt;uint8&gt;[4]"/>
    </sce:function>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "initial_of_a_value_that_may_be_absent",
        body: r#"  <sce:state>
    <sce:field name="limit" type="optional&lt;uint8&gt;" initial="none"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "initial_variant_undeclared_of_a_value_that_may_be_absent",
        body: r#"  <sce:state>
    <sce:field name="last" type="optional&lt;enum:tx_result&gt;" initial="lost"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/invalid-attribute",
        exit: 3,
    },
    Case {
        name: "initial_list_past_its_count",
        body: r#"  <sce:state>
    <sce:field name="marks" type="list&lt;uint8&gt;[2]" initial="1,2,3"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "initial_list_of_texts",
        body: r#"  <sce:state>
    <sce:field name="classes" type="list&lt;string[8]&gt;[2]" initial="a"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "value_read_unproven",
        body: r#"  <sce:operation name="tx">
    <sce:param name="age" type="optional&lt;uint32&gt;"/>
    <sce:require cond="age.value &gt; 0"/>
  </sce:operation>"#,
        code: "expression/optional-read-unproven",
        exit: 4,
    },
    Case {
        name: "null_beside_a_value_never_absent",
        body: r#"  <sce:operation name="tx">
    <sce:param name="age" type="uint32"/>
    <sce:require cond="age !== null"/>
  </sce:operation>"#,
        code: "expression/type-mismatch",
        exit: 4,
    },
    Case {
        name: "float_result",
        body: r#"  <sce:operation name="tx" result="float64"/>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "handle_outside_a_world_call",
        body: r#"  <sce:world>
    <sce:handle name="frame_buffer"/>
  </sce:world>
  <sce:operation name="tx">
    <sce:param name="buffer" type="handle:frame_buffer"/>
  </sce:operation>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "undeclared_handle",
        body: r#"  <sce:world>
    <sce:handle name="frame_buffer"/>
    <sce:call name="release">
      <sce:param name="buffer" type="handle:frame_pool"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/invalid-attribute",
        exit: 3,
    },
    // The names of each scope (item 4).
    Case {
        name: "param_named_result",
        body: r#"  <sce:operation name="tx">
    <sce:param name="result" type="uint8"/>
  </sce:operation>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "param_shadows_a_field",
        body: r#"  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:param name="open" type="bool"/>
  </sce:operation>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "handle_and_field_of_one_name",
        body: r#"  <sce:world>
    <sce:handle name="slot"/>
    <sce:world-state>
      <sce:field name="slot" type="uint8" initial="0"/>
    </sce:world-state>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "operation_named_init",
        body: r#"  <sce:operation name="init"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "two_operations_of_one_name",
        body: r#"  <sce:operation name="tx"/>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    // The declared failures (item 6).
    Case {
        name: "failure_of_no_result",
        body: r#"  <sce:operation name="tx">
    <sce:fails outcome="dropped"/>
  </sce:operation>"#,
        code: "validation/seam-outcome-undeclared",
        exit: 3,
    },
    Case {
        name: "failure_of_a_number",
        body: r#"  <sce:operation name="tx" result="uint8">
    <sce:fails outcome="dropped"/>
  </sce:operation>"#,
        code: "validation/seam-outcome-undeclared",
        exit: 3,
    },
    Case {
        name: "failure_no_variant_names",
        body: r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:fails outcome="lost"/>
  </sce:operation>"#,
        code: "validation/seam-outcome-undeclared",
        exit: 3,
    },
    Case {
        name: "init_of_two_successes",
        body: r#"  <sce:init result="enum:init_outcome"/>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-init-success",
        exit: 3,
    },
    Case {
        name: "init_of_no_success",
        body: r#"  <sce:init result="enum:init_outcome">
    <sce:fails outcome="ready"/>
    <sce:fails outcome="refused"/>
  </sce:init>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-init-success",
        exit: 3,
    },
    Case {
        name: "init_of_a_number",
        body: r#"  <sce:init result="uint8"/>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    // The initial values (item 3).
    Case {
        name: "field_without_initial",
        body: r#"  <sce:state>
    <sce:field name="open" type="bool"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/missing-attribute",
        exit: 3,
    },
    Case {
        name: "initial_not_a_truth_value",
        body: r#"  <sce:state>
    <sce:field name="open" type="bool" initial="yes"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "initial_byte_string",
        body: r#"  <sce:state>
    <sce:field name="last" type="bytes[4]" initial="ab"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "initial_variant_undeclared",
        body: r#"  <sce:state>
    <sce:field name="last" type="enum:tx_result" initial="lost"/>
  </sce:state>
  <sce:operation name="tx"/>"#,
        code: "validation/invalid-attribute",
        exit: 3,
    },
    // The eventual return (item 7) and the shapes every kind refuses.
    Case {
        name: "returns_within_nothing",
        body: r#"  <sce:operation name="tx">
    <sce:returns within="0ms"/>
  </sce:operation>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "two_states",
        body: r#"  <sce:state/>
  <sce:state/>
  <sce:operation name="tx"/>"#,
        code: "validation/duplicate-id",
        exit: 3,
    },
    Case {
        name: "no_operation",
        body: r#"  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>"#,
        code: "validation/empty-collection",
        exit: 3,
    },
    // The contracts (items 3 to 5).
    Case {
        name: "old_in_a_precondition",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:require cond="old(count) &lt; 8"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "old_inside_old",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:ensure cond="count === old(old(count))"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "old_of_result",
        body: r#"  <sce:operation name="tx" result="uint8">
    <sce:ensure cond="result === old(result)"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "byte_string_constant",
        body: r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
    <sce:require cond="frame === 'ab'"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "one_byte_read",
        body: r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
    <sce:require cond="frame[0] === 1"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "condition_of_an_enumeration",
        body: r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:ensure cond="result"/>
  </sce:operation>"#,
        code: "expression/unsupported-construct",
        exit: 4,
    },
    Case {
        name: "name_out_of_scope",
        body: r#"  <sce:operation name="tx" result="uint8">
    <sce:ensure cond="result &lt; limit"/>
  </sce:operation>"#,
        code: "expression/unknown-identifier",
        exit: 4,
    },
    Case {
        name: "world_field_in_a_world_call",
        body: r#"  <sce:world>
    <sce:world-state>
      <sce:field name="sent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="transmit" result="uint8">
      <sce:ensure cond="result === world.sent"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "expression/unknown-identifier",
        exit: 4,
    },
    // The functions of the world (the amendment of 2026-12-07).
    Case {
        name: "function_named_len",
        body: r#"  <sce:world>
    <sce:function name="len" result="uint8">
      <sce:param name="frame" type="bytes[8]"/>
    </sce:function>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "function_of_an_enumeration",
        body: r#"  <sce:world>
    <sce:function name="sent" result="bool">
      <sce:param name="outcome" type="enum:tx_result"/>
    </sce:function>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-type-unbounded",
        exit: 3,
    },
    Case {
        name: "function_of_no_result",
        body: r#"  <sce:world>
    <sce:function name="digest">
      <sce:param name="frame" type="bytes[8]"/>
    </sce:function>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/missing-attribute",
        exit: 3,
    },
    Case {
        name: "function_in_a_world_call",
        body: r#"  <sce:world>
    <sce:function name="even" result="bool">
      <sce:param name="frame" type="bytes[8]"/>
    </sce:function>
    <sce:call name="transmit" result="bool">
      <sce:param name="frame" type="bytes[8]"/>
      <sce:ensure cond="result === even(frame)"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "expression/unsupported-builtin",
        exit: 4,
    },
    // The frame (the amendment that states the frame, item 4).
    Case {
        name: "frame_of_no_world_state",
        body: r#"  <sce:operation name="tx">
    <sce:modifies field="world.sent"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-undeclared",
        exit: 3,
    },
    Case {
        name: "frame_of_no_abstract_field",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:modifies field="total"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-undeclared",
        exit: 3,
    },
    Case {
        name: "frame_of_the_abstract_state_in_the_init",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:init result="enum:init_outcome">
    <sce:fails outcome="refused"/>
    <sce:modifies field="count"/>
  </sce:init>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-modifies-undeclared",
        exit: 3,
    },
    Case {
        name: "frame_of_the_world_in_a_world_call",
        body: r#"  <sce:world>
    <sce:world-state>
      <sce:field name="sent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="transmit">
      <sce:modifies field="world.sent"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
        code: "validation/seam-modifies-undeclared",
        exit: 3,
    },
    Case {
        name: "frame_of_a_field_below_undeclared",
        body: r#"  <sce:import kind="seam" src="sce:std/link/link_tx.scxml" as="link"/>
  <sce:operation name="send">
    <sce:modifies field="world.link.world.sant"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-undeclared",
        exit: 3,
    },
    Case {
        name: "frame_of_old",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:modifies field="old(count)"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_of_the_result",
        body: r#"  <sce:operation name="tx" result="uint8">
    <sce:modifies field="result"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_of_a_parameter",
        body: r#"  <sce:operation name="tx">
    <sce:param name="frame" type="bytes[8]"/>
    <sce:modifies field="frame"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_of_a_part_of_a_field",
        body: r#"  <sce:state>
    <sce:field name="marks" type="list&lt;uint8&gt;[2..2]" initial="1,2"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:modifies field="marks[0]"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_of_a_seam_below_whole",
        body: r#"  <sce:import kind="seam" src="sce:std/link/link_tx.scxml" as="link"/>
  <sce:operation name="send">
    <sce:modifies field="world.link"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_of_a_record_below",
        body: r#"  <sce:import kind="seam" src="sce:std/link/link_tx.scxml" as="link"/>
  <sce:operation name="send">
    <sce:modifies field="world.link.world"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-not-a-field",
        exit: 3,
    },
    Case {
        name: "frame_twice",
        body: r#"  <sce:state>
    <sce:field name="count" type="uint8" initial="0"/>
  </sce:state>
  <sce:operation name="tx">
    <sce:modifies field="count"/>
    <sce:modifies field="count"/>
  </sce:operation>"#,
        code: "validation/seam-modifies-repeated",
        exit: 3,
    },
    // An operation that waits (docs/adr/0243, D1).
    // The grammar takes every spelling of a boolean; the reader takes `true`
    // and `false` alone.
    Case {
        name: "waits_spelled_as_a_number",
        body: r#"  <sce:operation name="tx" waits="1"/>"#,
        code: "validation/attribute-rule-violated",
        exit: 3,
    },
    Case {
        name: "handle_named_call_beside_an_operation_that_waits",
        body: r#"  <sce:world>
    <sce:handle name="call"/>
  </sce:world>
  <sce:operation name="tx" waits="true"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
    Case {
        name: "world_call_named_call_beside_an_operation_that_waits",
        body: r#"  <sce:world>
    <sce:call name="call"/>
  </sce:world>
  <sce:operation name="tx" waits="true"/>"#,
        code: "validation/seam-name-taken",
        exit: 3,
    },
];

/// The case of `CASES` named `name`.
fn case(name: &str) -> &'static Case {
    CASES
        .iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// Each refusal of a frame names what the frame wrote as `actual` and says in
/// its message why it is no field of the scope (docs/adr/0170, the amendment
/// that states the frame, item 4): a `world.` field of a seam with no world
/// state says the seam has none, a field of the abstract state in the init's
/// frame says the init sets it whole, a field of a seam below that seam does
/// not declare names the seam, and a field listed twice is the one listed.
/// Turns red if `FrameScope::judge` or `check_frames` gives another reason.
#[test]
fn a_frame_is_refused_with_the_name_it_writes_and_why() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (name, actual, says) in [
        (
            "frame_of_no_world_state",
            "world.sent",
            "the seam declares no world state",
        ),
        (
            "frame_of_the_abstract_state_in_the_init",
            "count",
            "which the init sets whole",
        ),
        (
            "frame_of_a_field_below_undeclared",
            "world.link.world.sant",
            "the seam below imported as `link`",
        ),
        ("frame_of_old", "old(count)", "`old(e)` names the value"),
        ("frame_of_a_parameter", "frame", "`frame` is a parameter"),
        ("frame_twice", "count", "lists `count` twice"),
    ] {
        let case = case(name);
        let file = format!("{name}.scxml");
        std::fs::write(dir.path().join(&file), seam(name, case.body)).expect("write case");
        let (exit, record) = refusal(dir.path(), &file).expect("refused");
        assert_eq!(exit, 3, "{name}: {record}");
        assert_eq!(record["code"], case.code, "{name}: {record}");
        assert_eq!(record["actual"], actual, "{name}: {record}");
        let message = record["message"].as_str().unwrap_or("");
        assert!(message.contains(says), "{name}: {record}");
    }
}

/// The one diagnostic record a refused `check` writes, and its exit code.
fn refusal(dir: &Path, file: &str) -> Result<(i32, serde_json::Value), String> {
    let output = check(dir, file, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(format!("accepted the document; stderr: {stderr}"));
    }
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    let record = match lines.as_slice() {
        [one] => serde_json::from_str(one).map_err(|e| format!("{e}: {stderr}"))?,
        _ => return Err(format!("expected one record:\n{stderr}")),
    };
    Ok((output.status.code().unwrap_or(-1), record))
}

#[test]
fn each_rule_of_a_seam_is_refused_by_its_code() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut failures = Vec::new();
    for case in CASES {
        let file = format!("{}.scxml", case.name);
        std::fs::write(dir.path().join(&file), seam(case.name, case.body)).expect("write case");
        match refusal(dir.path(), &file) {
            Ok((exit, record)) => {
                if record["code"] != case.code || exit != case.exit {
                    failures.push(format!(
                        "{}: {} (exit {exit}), want {} (exit {}): {record}",
                        case.name, record["code"], case.code, case.exit
                    ));
                }
            }
            Err(why) => failures.push(format!("{}: {why}", case.name)),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases are not refused by their rule:\n{}",
        failures.len(),
        CASES.len(),
        failures.join("\n")
    );
}

/// The refusal of an unbounded type names what it read and every type a
/// seam takes, so the author reads the repair in the record.
#[test]
fn an_unbounded_type_is_refused_with_the_types_a_seam_takes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let case = &CASES[0];
    std::fs::write(
        dir.path().join("unbounded_bytes.scxml"),
        seam(case.name, case.body),
    )
    .expect("write case");
    let (exit, record) = refusal(dir.path(), "unbounded_bytes.scxml").expect("refused");
    assert_eq!(exit, 3, "{record}");
    assert_eq!(record["code"], "validation/seam-type-unbounded", "{record}");
    assert_eq!(record["actual"], "bytes", "{record}");
    let expected: Vec<&str> = sce_build::forge::seam::VALUE_TYPES.to_vec();
    assert_eq!(record["expected"], serde_json::json!(expected), "{record}");
}

/// The standard library's transmit seam, the decision's example, is accepted
/// and named a seam on its manifest; each of its contracts is judged in its
/// scope (the world call's reads `sent` by name, the operation's
/// `world.sent`), so a reading in the other's scope would have refused it.
#[test]
fn the_standard_transmit_seam_is_accepted_as_a_seam() {
    let output = check(&repo_root(), "stdlib/link/link_tx.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("check writes one manifest line");
    assert_eq!(
        manifest["document_kind"]["name"], "seam",
        "the manifest names another kind: {manifest}"
    );
}

/// Every form a seam's document takes, in one document: a world of a handle,
/// a world state of a fixed array and a call over the handle, an abstract state
/// of each bounded type, an init with a parameter and a declared failure, and
/// operations whose contracts read `slice`, `len`, `old`, `world` and an
/// enumeration's variant.
const EVERY_FORM: &str = r#"  <sce:world>
    <sce:handle name="frame_buffer"/>
    <sce:world-state>
      <sce:field name="sent" type="bytes[16]" initial=""/>
      <sce:field name="lent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="borrow" result="optional&lt;handle:frame_buffer&gt;">
      <sce:modifies field="lent"/>
      <sce:ensure cond="lent &gt;= old(lent)"/>
    </sce:call>
    <sce:call name="release">
      <sce:param name="buffer" type="handle:frame_buffer"/>
      <sce:require cond="lent &gt; 0"/>
      <sce:modifies field="lent"/>
      <sce:ensure cond="lent + 1 === old(lent)"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="open" type="bool" initial="false"/>
    <sce:field name="count" type="int16" initial="-3"/>
    <sce:field name="last" type="enum:tx_result" initial="dropped"/>
    <sce:field name="marks" type="list&lt;uint8&gt;[3..3]" initial="1,2,3"/>
    <sce:field name="label" type="string[8]" initial=""/>
  </sce:state>
  <sce:init result="enum:init_outcome">
    <sce:param name="budget" type="uint32"/>
    <sce:fails outcome="refused"/>
    <sce:require cond="budget &gt; 0"/>
    <sce:modifies field="world.lent"/>
    <sce:ensure cond="result === init_outcome.ready ? world.lent === 0 : true"/>
  </sce:init>
  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[16]"/>
    <sce:fails outcome="dropped"/>
    <sce:returns within="250us"/>
    <sce:require cond="open &amp;&amp; len(frame) &gt; 2"/>
    <sce:modifies field="count"/>
    <sce:modifies field="last"/>
    <sce:modifies field="world.sent"/>
    <sce:ensure cond="result === tx_result.sent ? slice(world.sent, 0, 2) === slice(frame, 0, 2) : world.sent === old(world.sent)"/>
    <sce:ensure cond="last === result &amp;&amp; count === old(count) + 1"/>
  </sce:operation>
  <sce:operation name="close">
    <sce:modifies field="open"/>
    <sce:ensure cond="!open"/>
  </sce:operation>"#;

#[test]
fn a_seam_of_every_form_is_accepted() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("every_form.scxml"),
        seam("every_form", EVERY_FORM),
    )
    .expect("write document");
    let output = check(dir.path(), "every_form.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A seam of one operation and nothing else, a function of its arguments (a
/// pure seam, docs/adr/0170, D4): the world, the abstract state and the init
/// are each optional, so the document is accepted and read with none of them,
/// and the one enumeration it names is the one its types name.
#[test]
fn a_seam_of_one_operation_alone_is_accepted() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("pure.scxml"), seam("pure", PLAIN_OPERATION))
        .expect("write document");
    let output = check(dir.path(), "pure.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let text = seam("pure", PLAIN_OPERATION);
    let label = DocumentLabel {
        identifier: "pure",
        diagnostic_label: "pure.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .expect("the document parses")
        .expect("the forge entry point claims a seam");
    let ForgeDocument::Seam(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    assert!(
        m.world.handles.is_empty() && m.world.state.is_empty() && m.world.calls.is_empty(),
        "a world was read"
    );
    assert!(m.state.is_empty(), "an abstract state was read");
    assert!(m.init.is_none(), "an init was read");
    let operations: Vec<&str> = m.operations.iter().map(|op| op.name.as_str()).collect();
    assert_eq!(operations, ["tx"]);
    assert_eq!(m.enum_aliases(), ["tx_result"]);
}

/// One operation whose byte string's bound is named, `frame_max`, and written
/// 64.
const NAMED_BOUND: &str = r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[frame_max=64]"/>
  </sce:operation>"#;

/// A seam's byte string may carry a named bound, read at the number the
/// deployment gives the name and at the written number when it gives none,
/// as every document's bound is (docs/adr/0170, the amendment for the first
/// seam written above another, item 4). Turns red if the seam's reader reads a
/// type without the deployment's limits (`read_type` in
/// `forge/parser/seam.rs` calling `read_written_type` again in place of
/// `read_resolved_type`), or if a named bound is refused as no bounded type
/// (`admits` in `forge/seam.rs` holding a byte string to `written` again).
#[test]
fn a_named_bound_of_a_seam_is_read_at_the_number_the_deployment_gives() {
    let text = seam("framed", NAMED_BOUND);
    let label = DocumentLabel {
        identifier: "framed",
        diagnostic_label: "framed.scxml",
    };
    let frame_bound = |limits: &Limits| -> Bound {
        let _scope = sce_build::limits::scope(limits);
        let parsed = parse_forge_with_imports(&text, label)
            .expect("the document parses")
            .expect("the forge entry point claims a seam");
        let ForgeDocument::Seam(m) = &parsed.document else {
            panic!("read as {:?}", parsed.document.kind());
        };
        match &m.operations[0].params[0].sce_type {
            SeamType::Value(TypeOf::Bytes { max }) => max.clone(),
            other => panic!("the frame is read as {other}"),
        }
    };
    let written = frame_bound(&Limits::none());
    assert_eq!(
        (written.max, written.limit.as_deref()),
        (64, Some("frame_max")),
        "with no limit the bound is the number written"
    );
    let moved = frame_bound(&Limits::parse(["frame_max=2048"]).expect("a limit"));
    assert_eq!(
        (moved.max, moved.limit.as_deref()),
        (2048, Some("frame_max")),
        "the deployment's number replaces the written one"
    );
    let other = frame_bound(&Limits::parse(["room=9"]).expect("a limit"));
    assert_eq!(
        other.max, 64,
        "a limit of another name leaves the bound as written"
    );

    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("framed.scxml"), &text).expect("write document");
    for extra in [&[][..], &["--limit", "frame_max=2048"][..]] {
        let output = check(dir.path(), "framed.scxml", extra);
        assert!(
            output.status.success(),
            "a seam of a named bound is accepted with {extra:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// What the reader makes of the document of every form: each declaration in
/// its place, each type and initial value as written, the duration in
/// microseconds, and each frame as the list it states (docs/adr/0170, the
/// amendment that states the frame, item 3), the fields of the world apart
/// from the rest. Turns red if `read_modifies` reads no `<sce:modifies>`, or
/// if `SeamFrame::of` puts a `world.` field among the bare ones.
#[test]
fn a_seam_is_read_into_its_model() {
    let text = seam("every_form", EVERY_FORM);
    let label = DocumentLabel {
        identifier: "every_form",
        diagnostic_label: "every_form.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .expect("the document parses")
        .expect("the forge entry point claims a seam");
    let ForgeDocument::Seam(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    assert_eq!(m.name, "every_form");
    let handles: Vec<&str> = m.world.handles.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(handles, ["frame_buffer"]);
    let world_state: Vec<&str> = m.world.state.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(world_state, ["sent", "lent"]);
    let calls: Vec<&str> = m.world.calls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(calls, ["borrow", "release"]);
    assert_eq!(
        m.world.calls[0].result.as_ref().map(ToString::to_string),
        Some("optional<handle:frame_buffer>".to_string())
    );
    assert_eq!(
        m.world.calls[1].params[0].sce_type.to_string(),
        "handle:frame_buffer"
    );
    let state: Vec<(String, String)> = m
        .state
        .iter()
        .map(|f| (f.name.clone(), f.sce_type.to_string()))
        .collect();
    assert_eq!(
        state,
        [
            ("open".to_string(), "bool".to_string()),
            ("count".to_string(), "int16".to_string()),
            ("last".to_string(), "enum:tx_result".to_string()),
            ("marks".to_string(), "list<uint8>[3..3]".to_string()),
            ("label".to_string(), "string[8]".to_string()),
        ]
    );
    use sce_build::forge::model::SeamLiteral;
    assert_eq!(m.state[0].initial, SeamLiteral::Bool(false));
    assert_eq!(m.state[1].initial, SeamLiteral::Int(-3));
    assert_eq!(m.state[2].initial, SeamLiteral::Variant("dropped".into()));
    assert_eq!(
        m.state[3].initial,
        SeamLiteral::Array(vec![
            SeamLiteral::Int(1),
            SeamLiteral::Int(2),
            SeamLiteral::Int(3)
        ])
    );
    assert_eq!(m.state[4].initial, SeamLiteral::EmptyText);
    assert_eq!(m.world.state[0].initial, SeamLiteral::EmptyBytes);
    let init = m.init.as_ref().expect("the init is read");
    assert_eq!(init.result.to_string(), "enum:init_outcome");
    let init_fails: Vec<&str> = init.fails.iter().map(|f| f.outcome.as_str()).collect();
    assert_eq!(init_fails, ["refused"]);
    assert_eq!(init.params[0].name, "budget");
    let ops: Vec<&str> = m.operations.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(ops, ["tx", "close"]);
    let tx = &m.operations[0];
    assert_eq!(tx.returns_within_us, Some(250));
    assert_eq!(tx.requires.len(), 1);
    assert_eq!(tx.ensures.len(), 2);
    assert_eq!(tx.requires[0].cond, "open && len(frame) > 2");
    assert_eq!(m.operations[1].result, None);
    assert_eq!(m.enum_aliases(), ["tx_result", "init_outcome"]);

    let written: Vec<&str> = tx.modifies.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(written, ["count", "last", "world.sent"]);
    let frame = tx.frame();
    assert_eq!(
        frame.bare.iter().map(String::as_str).collect::<Vec<_>>(),
        ["count", "last"]
    );
    assert_eq!(
        frame.world.iter().map(String::as_str).collect::<Vec<_>>(),
        ["sent"]
    );
    let close = m.operations[1].frame();
    assert_eq!(
        close.bare.iter().map(String::as_str).collect::<Vec<_>>(),
        ["open"]
    );
    assert!(close.world.is_empty(), "{close:?}");
    let init_frame = init.frame();
    assert!(init_frame.bare.is_empty(), "{init_frame:?}");
    assert_eq!(
        init_frame
            .world
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["lent"]
    );
    for call in &m.world.calls {
        assert_eq!(
            call.frame()
                .bare
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["lent"],
            "{}",
            call.name
        );
    }
}

/// The fixture of a value that may be absent and a list of a count at every
/// place a seam writes one.
fn inquiry() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/inquiry.scxml")
}

/// A value that may be absent and a list of a count are types of a seam
/// (docs/adr/0170, the amendment for a value that may be absent, items 1 to
/// 3): the fixture `inquiry`, which writes each as a field of the world state
/// and of the abstract state and as a parameter and a result of a world call
/// and of an operation, is accepted with every contract that reads them
/// (`null` beside `===` and `!==`, an optional value compared with another and
/// with a present one, `??`, `.value` under each narrowing, `len`, an element
/// by its index, an element that is a text measured, two lists compared
/// whole), and each is read into the model as its type and the literal it
/// starts at: `null` as no value, a literal of the value a present one holds,
/// the empty string as the list of none, and the literals of a list's first
/// values. A value that may be absent holds what an element of a list may be,
/// a text and a byte string of a written bound among them. Turns red if
/// `forge::seam::admits` refuses `optional<T>` or `list<T>[N]`, or holds a
/// value that may be absent to a scalar (`admits_element`), if `literal` in
/// `forge::parser::seam` reads `null` or the
/// empty list otherwise, or if `judge_clauses` in `forge::seam` types no
/// element of a list a path names (`world.classes[0]`).
#[test]
fn a_value_that_may_be_absent_and_a_list_of_a_count_are_read_into_the_model() {
    use sce_build::forge::model::SeamLiteral;
    let output = check(
        &repo_root(),
        "sce-build/tests/fixtures/seam/inquiry.scxml",
        &[],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(inquiry()).expect("read the fixture");
    let label = DocumentLabel {
        identifier: "inquiry",
        diagnostic_label: "inquiry.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .expect("the document parses")
        .expect("the forge entry point claims a seam");
    let ForgeDocument::Seam(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    let typed = |fields: &[sce_build::forge::model::SeamField]| -> Vec<(String, String)> {
        fields
            .iter()
            .map(|f| (f.name.clone(), f.sce_type.to_string()))
            .collect()
    };
    assert_eq!(
        typed(&m.world.state),
        [
            ("asked".to_string(), "optional<uint32>".to_string()),
            ("classes".to_string(), "list<string[8]>[2]".to_string()),
            ("label".to_string(), "optional<string[8]>".to_string()),
        ]
    );
    assert_eq!(m.world.state[0].initial, SeamLiteral::Null);
    assert_eq!(m.world.state[1].initial, SeamLiteral::Array(Vec::new()));
    assert_eq!(m.world.state[2].initial, SeamLiteral::Null);
    assert_eq!(
        typed(&m.state),
        [
            ("last".to_string(), "optional<enum:tx_result>".to_string()),
            ("limit".to_string(), "optional<uint8>".to_string()),
            ("marks".to_string(), "list<uint16>[4]".to_string()),
        ]
    );
    assert_eq!(m.state[0].initial, SeamLiteral::Null);
    assert_eq!(m.state[1].initial, SeamLiteral::Int(3));
    assert_eq!(
        m.state[2].initial,
        SeamLiteral::Array(vec![SeamLiteral::Int(1), SeamLiteral::Int(2)])
    );
    let written = |params: &[sce_build::forge::model::SeamParam]| -> Vec<String> {
        params.iter().map(|p| p.sce_type.to_string()).collect()
    };
    let ask = &m.world.calls[0];
    assert_eq!(
        written(&ask.params),
        ["optional<uint32>", "list<string[8]>[2]"]
    );
    assert_eq!(
        ask.result.as_ref().map(ToString::to_string),
        Some("optional<uint16>".to_string())
    );
    let begin = &m.operations[0];
    assert_eq!(
        written(&begin.params),
        ["optional<uint32>", "list<string[8]>[2]", "list<uint16>[4]"]
    );
    assert_eq!(
        begin.result.as_ref().map(ToString::to_string),
        Some("optional<uint16>".to_string())
    );
    // A text and a byte string that may be absent, of a written bound.
    let note = &m.world.calls[1];
    assert_eq!(
        written(&note.params),
        ["optional<string[8]>", "optional<bytes[4]>"]
    );
    assert_eq!(
        note.result.as_ref().map(ToString::to_string),
        Some("optional<string[8]>".to_string())
    );
    let tag = &m.operations[1];
    assert_eq!(
        written(&tag.params),
        ["optional<string[8]>", "optional<bytes[4]>", "string[8]"]
    );
    assert_eq!(
        tag.result.as_ref().map(ToString::to_string),
        Some("optional<string[8]>".to_string())
    );
    assert_eq!(m.enum_aliases(), ["tx_result"]);
}

/// A backend that does not generate a seam, named on the command line,
/// refuses the document by name (`generate/unsupported-feature`, exit 7):
/// the document is read and checked first, and only generating it is
/// refused (docs/adr/0170, D2).
#[test]
fn a_backend_that_does_not_generate_a_seam_refuses_it_by_name() {
    let output = check(&repo_root(), "stdlib/link/link_tx.scxml", &["-l", "python"]);
    assert_eq!(
        output.status.code(),
        Some(7),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    let record: serde_json::Value =
        serde_json::from_str(stderr.lines().next().unwrap_or("")).expect("one record");
    assert_eq!(record["code"], "generate/unsupported-feature", "{record}");
    let message = record["message"].as_str().unwrap_or("");
    assert!(
        message.contains("seam 'link_tx'") && message.contains("docs/adr/0170, D2"),
        "{record}"
    );
}

/// An algorithm whose signature promises what its return is.
const ENSURED_ALGORITHM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="ensured_checksum" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="uint32"/>
    <sce:ensure cond="result &lt; 256"/>
  </sce:signature>
  <sce:body>
    <sce:var name="sum" type="uint32" init="0"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(data)" max-iter="256">
      <sce:assign target="sum" expr="(sum + data[i]) % 256"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="sum"/>
  </sce:body>
</scxml>
"#;

/// `ENSURED_ALGORITHM` with its postcondition replaced by `ensure`.
fn ensured_algorithm_with(ensure: &str) -> String {
    ENSURED_ALGORITHM.replace(r#"<sce:ensure cond="result &lt; 256"/>"#, ensure)
}

/// An algorithm's postcondition is typed in the scope of its parameters and
/// `result` (docs/adr/0170, the amendment of order step 2, item 8): accepted
/// as written, and refused where it names what its scope does not hold, nests
/// `old`, or where a parameter takes the name `result` reads its return by.
#[test]
fn an_algorithm_postcondition_is_typed_in_its_signatures_scope() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("ensured_checksum.scxml"), ENSURED_ALGORITHM)
        .expect("write document");
    let output = check(dir.path(), "ensured_checksum.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let refused = [
        (
            "unknown_name",
            ensured_algorithm_with(r#"<sce:ensure cond="result &lt; limit"/>"#),
            "expression/unknown-identifier",
            4,
        ),
        (
            "nested_old",
            ensured_algorithm_with(r#"<sce:ensure cond="result &lt; old(old(len(data)))"/>"#),
            "expression/unsupported-construct",
            4,
        ),
        (
            "number_condition",
            ensured_algorithm_with(r#"<sce:ensure cond="result + 1"/>"#),
            "expression/type-mismatch",
            4,
        ),
        (
            "param_named_result",
            ENSURED_ALGORITHM.replace(
                r#"<sce:param name="data" type="bytes[256]"/>"#,
                r#"<sce:param name="data" type="bytes[256]"/>
    <sce:param name="result" type="uint8"/>"#,
            ),
            "validation/attribute-rule-violated",
            3,
        ),
    ];
    let mut failures = Vec::new();
    for (name, document, code, exit) in &refused {
        let file = format!("{name}.scxml");
        std::fs::write(dir.path().join(&file), document).expect("write case");
        match refusal(dir.path(), &file) {
            Ok((got_exit, record)) => {
                if record["code"] != *code || got_exit != *exit {
                    failures.push(format!(
                        "{name}: {} (exit {got_exit}), want {code} (exit {exit}): {record}",
                        record["code"]
                    ));
                }
            }
            Err(why) => failures.push(format!("{name}: {why}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An algorithm's postcondition is a line of its pseudocode page, and the
/// page reads back as the same document.
#[test]
fn an_algorithm_postcondition_reads_back_from_its_rendering() {
    let label = DocumentLabel {
        identifier: "ensured_checksum",
        diagnostic_label: "ensured_checksum.scxml",
    };
    let parsed = parse_forge_with_imports(ENSURED_ALGORITHM, label)
        .expect("the document parses")
        .expect("the forge entry point claims an algorithm");
    let ForgeDocument::Algorithm(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    let ensures: Vec<&str> = m
        .signature
        .ensures
        .iter()
        .map(|c| c.cond.as_str())
        .collect();
    assert_eq!(ensures, ["result < 256"]);

    let rendered = sce_build::forge::pseudo::render(&parsed.document).expect("rendered");
    assert!(
        rendered
            .lines()
            .any(|line| line.trim_start().starts_with("ensure ")),
        "no ensure line:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).expect("the rendering reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&parsed.document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "the rendering:\n{rendered}"
    );
}

/// The fixture of a seam written above another, over the standard library's
/// `link_tx` imported as `link`: its contracts read the seam below as
/// world state, `world.link.open` and `world.link.world.sent`, and are typed
/// in that scope, so the seam is accepted.
#[test]
fn a_seam_above_another_reads_the_seam_below_as_world_state() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam");
    let output = check(&dir, "transport.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A seam above `link_tx` whose operation `send` holds `ensure` as its
/// postcondition.
fn above_link(ensure: &str) -> String {
    seam(
        "above",
        &format!(
            r#"  <sce:import kind="seam" src="sce:std/link/link_tx.scxml" as="link"/>
  <sce:operation name="send" result="enum:tx_result">
    <sce:param name="frame" type="bytes[64]"/>
    <sce:require cond="world.link.open"/>
    <sce:ensure cond="{ensure}"/>
  </sce:operation>"#
        ),
    )
}

/// The world state of a seam below is a record of the fields it declares: a
/// field it does not declare is refused as no member of it, and the record's
/// members are named.
#[test]
fn a_field_the_seam_below_does_not_declare_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("above.scxml"),
        above_link("result === tx_result.sent ? world.link.world.sant === frame : true"),
    )
    .expect("write the seam");
    let (exit, record) = refusal(dir.path(), "above.scxml").expect("refused");
    assert_eq!(exit, 4, "{record}");
    assert_eq!(record["code"], "expression/unknown-member", "{record}");
    assert_eq!(record["actual"], "world.link.world.sant", "{record}");
}

/// A seam is defined by the seams below it, so seams below one another in a
/// cycle are refused as such (docs/adr/0170, the amendment for the first seam
/// written above another, item 2), not as a cycle of imports of any kind.
#[test]
fn seams_below_one_another_in_a_cycle_are_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (name, other) in [("upper", "lower"), ("lower", "upper")] {
        std::fs::write(
            dir.path().join(format!("{name}.scxml")),
            seam(
                name,
                &format!(
                    r#"  <sce:import kind="seam" src="{other}.scxml" as="{other}"/>
  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
  </sce:operation>"#
                ),
            ),
        )
        .expect("write the seam");
    }
    let (exit, record) = refusal(dir.path(), "upper.scxml").expect("refused");
    assert_eq!(exit, 3, "{record}");
    assert_eq!(record["code"], "validation/seam-below-cycle", "{record}");
    let message = record["message"].as_str().unwrap_or("");
    assert!(
        message.contains("upper.scxml") && message.contains("lower.scxml"),
        "{record}"
    );
}

/// The record an operation answers in the cases below, `answer.scxml`: an
/// outcome of `sce:std/link/tx_result` imported as `alias`, and a count,
/// with `extra` fields beside them.
fn answer(alias: &str, extra: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="answer" sce:event-name="seam.answer">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="{alias}"/>
  <datamodel>
    <data id="outcome" sce:type="enum:{alias}" sce:direction="in"/>
    <data id="count" sce:type="uint32" sce:direction="in"/>
{extra}
  </datamodel>
</scxml>
"#
    )
}

/// A seam whose operation answers `answer`, its postcondition reading the
/// record field by field: the outcome decides what the state becomes, and the
/// count is the state after.
const ANSWERS_A_RECORD: &str = r#"  <sce:import kind="event-schema" src="answer.scxml" as="answer"/>
  <sce:state>
    <sce:field name="count" type="uint32" initial="0"/>
  </sce:state>
  <sce:operation name="tally" result="record:answer">
    <sce:require cond="count &lt; 100"/>
    <sce:modifies field="count"/>
    <sce:ensure cond="result.outcome === tx_result.sent ? count === old(count) + 1 : count === old(count)"/>
    <sce:ensure cond="result.count === count"/>
  </sce:operation>"#;

/// Write the seam `name` of `body` and the record `record` as
/// `answer.scxml` beside it into `dir`.
fn with_answer(dir: &Path, name: &str, body: &str, record: &str) {
    std::fs::write(dir.join("answer.scxml"), record).expect("write the record");
    std::fs::write(dir.join(format!("{name}.scxml")), seam(name, body)).expect("write the seam");
}

/// An operation answers a record, and its postcondition reads the record's
/// fields as `result.<field>`, each of its type: an enumeration's variant
/// compared with its variant, a count with a count. Turns red if the reader
/// refuses a record at an operation's result (`Slot::OperationResult`), or if
/// the contract's scope holds no field of it (`Scope::result_fields` in
/// `forge::seam`).
#[test]
fn an_operation_answers_a_record_its_postcondition_reads_field_by_field() {
    let dir = tempfile::tempdir().expect("tempdir");
    with_answer(
        dir.path(),
        "tally",
        ANSWERS_A_RECORD,
        &answer("tx_result", ""),
    );
    let output = check(dir.path(), "tally.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Each place a record is not taken is refused by its rule: a parameter of a
/// record (a record answers, it is not passed), a result whose alias no
/// event-schema import names, a record of a field that is neither a scalar of
/// a seam nor a byte string or a text of a bound (a float), a
/// record whose enumeration the seam imports by another alias than the
/// record's, and a postcondition that reads a field the record does not
/// declare. Turns red if any of them is accepted, or refused by another rule
/// (`check_records` and `check_contracts` in `forge::seam`).
#[test]
fn a_record_is_refused_where_a_seam_does_not_take_one() {
    struct RecordCase {
        name: &'static str,
        body: String,
        record: String,
        code: &'static str,
    }
    let cases = [
        RecordCase {
            name: "record_param",
            body: r#"  <sce:import kind="event-schema" src="answer.scxml" as="answer"/>
  <sce:operation name="tally">
    <sce:param name="given" type="record:answer"/>
  </sce:operation>"#
                .to_string(),
            record: answer("tx_result", ""),
            code: "validation/seam-type-unbounded",
        },
        RecordCase {
            name: "record_unimported",
            body: r#"  <sce:operation name="tally" result="record:answer"/>"#.to_string(),
            record: answer("tx_result", ""),
            code: "validation/invalid-attribute",
        },
        RecordCase {
            name: "record_of_a_float",
            body: ANSWERS_A_RECORD.to_string(),
            record: answer(
                "tx_result",
                r#"    <data id="ratio" sce:type="float64" sce:direction="in"/>"#,
            ),
            code: "validation/attribute-rule-violated",
        },
        RecordCase {
            name: "record_of_another_alias",
            body: ANSWERS_A_RECORD.to_string(),
            record: answer("sent_or_dropped", ""),
            code: "validation/attribute-rule-violated",
        },
        RecordCase {
            name: "record_field_undeclared",
            body: ANSWERS_A_RECORD.replace("result.count === count", "result.total === count"),
            record: answer("tx_result", ""),
            code: "expression/unknown-member",
        },
    ];
    let mut failures = Vec::new();
    for case in &cases {
        let dir = tempfile::tempdir().expect("tempdir");
        with_answer(dir.path(), case.name, &case.body, &case.record);
        match refusal(dir.path(), &format!("{}.scxml", case.name)) {
            Ok((_, record)) => {
                if record["code"] != case.code {
                    failures.push(format!(
                        "{}: {}, want {}: {record}",
                        case.name, record["code"], case.code
                    ));
                }
            }
            Err(why) => failures.push(format!("{}: {why}", case.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A record an operation answers holds a byte string and a text of a bound
/// beside its scalars (docs/adr/0170, the amendment of 2026-12-07), and its
/// postcondition reads their lengths. Turns red if `admits_in_record` in
/// `forge::seam` refuses a byte string or a text.
#[test]
fn a_record_holds_a_byte_string_and_a_text_of_a_bound() {
    let dir = tempfile::tempdir().expect("tempdir");
    let anchor = r#"    <sce:ensure cond="result.count === count"/>"#;
    assert!(ANSWERS_A_RECORD.contains(anchor), "the anchor moved");
    let body = ANSWERS_A_RECORD.replace(
        anchor,
        r#"    <sce:ensure cond="result.count === count"/>
    <sce:ensure cond="len(result.label) &lt;= 8 &amp;&amp; len(result.digest) &lt;= 4"/>"#,
    );
    with_answer(
        dir.path(),
        "tally",
        &body,
        &answer(
            "tx_result",
            r#"    <data id="label" sce:type="string[8]" sce:direction="in"/>
    <data id="digest" sce:type="bytes[4]" sce:direction="in"/>"#,
        ),
    );
    let output = check(dir.path(), "tally.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A record an operation answers holds a scalar that may be absent
/// (docs/adr/0170, the amendment for a value that may be absent, item 1),
/// which its postcondition tests against `null` and reads with `??`; a list is
/// no field of one. Turns red if `admits_in_record` in `forge::seam` refuses a
/// value that may be absent or takes a list, or if the contract's scope types
/// no such field of the record.
#[test]
fn a_record_holds_a_scalar_that_may_be_absent_and_no_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let anchor = r#"    <sce:ensure cond="result.count === count"/>"#;
    assert!(ANSWERS_A_RECORD.contains(anchor), "the anchor moved");
    let body = ANSWERS_A_RECORD.replace(
        anchor,
        r#"    <sce:ensure cond="result.count === count"/>
    <sce:ensure cond="result.seen === null || (result.seen ?? 0) &lt;= count"/>"#,
    );
    with_answer(
        dir.path(),
        "tally",
        &body,
        &answer(
            "tx_result",
            r#"    <data id="seen" sce:type="optional&lt;uint32&gt;" sce:direction="in"/>"#,
        ),
    );
    let output = check(dir.path(), "tally.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let dir = tempfile::tempdir().expect("tempdir");
    with_answer(
        dir.path(),
        "tally",
        ANSWERS_A_RECORD,
        &answer(
            "tx_result",
            r#"    <data id="codes" sce:type="list&lt;uint8&gt;[4]" sce:direction="in"/>"#,
        ),
    );
    let (exit, record) = refusal(dir.path(), "tally.scxml").expect("refused");
    assert_eq!(exit, 3, "{record}");
    assert_eq!(
        record["code"], "validation/attribute-rule-violated",
        "{record}"
    );
    assert!(
        record.to_string().contains("the field `codes` is"),
        "{record}"
    );
}

/// A function of the world (docs/adr/0170, the amendment of 2026-12-07) is
/// applied by its name in an operation's postcondition, at the types of its
/// parameters, and answers the type of its result: a byte string compared with
/// the operation's own. Turns red if `check_contracts` in `forge::seam` puts
/// no function in an operation's scope (`judge_clauses`' `functions`), or if
/// the reader refuses `<sce:function>` in `<sce:world>`.
#[test]
fn a_function_of_the_world_is_applied_in_a_postcondition() {
    let dir = tempfile::tempdir().expect("tempdir");
    let body = r#"  <sce:world>
    <sce:function name="digest" result="bytes[4]">
      <sce:param name="frame" type="bytes[8]"/>
      <sce:param name="salt" type="uint16"/>
    </sce:function>
  </sce:world>
  <sce:operation name="seal" result="bytes[4]">
    <sce:param name="frame" type="bytes[8]"/>
    <sce:ensure cond="result === digest(frame, 7)"/>
  </sce:operation>"#;
    std::fs::write(dir.path().join("seal.scxml"), seam("seal", body)).expect("write the seam");
    let output = check(dir.path(), "seal.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A seam whose operation waits, `fetch`, and one whose operation does not,
/// `peek`, with a world that takes the handle of a call.
const WAITING: &str = r#"  <sce:world>
    <sce:call name="answer" result="uint16">
      <sce:param name="asked" type="handle:call"/>
      <sce:param name="key" type="uint16"/>
    </sce:call>
  </sce:world>
  <sce:operation name="fetch" result="uint16" waits="true">
    <sce:param name="key" type="uint16"/>
  </sce:operation>
  <sce:operation name="peek" result="uint16" waits="false">
    <sce:param name="key" type="uint16"/>
  </sce:operation>"#;

/// docs/adr/0243, D1: `waits` is read into the operation, `false` where it
/// is `false` or not written, and a seam of an operation that waits holds the
/// world's handle `call` first, which no element writes and a world call
/// takes by name. Red if `read_waits` reads every operation as one that does
/// not wait, or if `parse_seam` does not give the world the handle, so that
/// `handle:call` is refused as no handle of the world.
#[test]
fn an_operation_that_waits_is_read_with_the_handle_of_its_call() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("waiting.scxml"), seam("waiting", WAITING))
        .expect("write document");
    let output = check(dir.path(), "waiting.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let text = seam("waiting", WAITING);
    let label = DocumentLabel {
        identifier: "waiting",
        diagnostic_label: "waiting.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .expect("the document parses")
        .expect("the forge entry point claims a seam");
    let ForgeDocument::Seam(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    let waits: Vec<(&str, bool)> = m
        .operations
        .iter()
        .map(|op| (op.name.as_str(), op.waits))
        .collect();
    assert_eq!(waits, [("fetch", true), ("peek", false)]);
    assert!(m.waits());
    let handles: Vec<(&str, Option<u32>)> = m
        .world
        .handles
        .iter()
        .map(|h| (h.name.as_str(), h.source_line))
        .collect();
    assert_eq!(
        handles,
        [("call", None)],
        "the world holds the call's handle"
    );
}

/// docs/adr/0243, D1: a seam above another calls the seam below's operations
/// as world calls, made on the thread the operation above runs on, so a seam
/// below of an operation that waits is refused on the import. Red if
/// `belows` reads it as a seam below.
#[test]
fn a_seam_below_of_an_operation_that_waits_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("waiting.scxml"), seam("waiting", WAITING))
        .expect("write the seam below");
    std::fs::write(
        dir.path().join("above.scxml"),
        seam(
            "above",
            r#"  <sce:import kind="seam" src="waiting.scxml" as="waiting"/>
  <sce:operation name="tx" result="uint16">
    <sce:param name="key" type="uint16"/>
  </sce:operation>"#,
        ),
    )
    .expect("write the seam above");
    let (exit, record) = refusal(dir.path(), "above.scxml").expect("refused");
    assert_eq!(exit, 3, "{record}");
    assert_eq!(
        record["code"], "validation/attribute-rule-violated",
        "{record}"
    );
    let message = record["message"].as_str().unwrap_or("");
    assert!(
        message.contains("the operation 'fetch' that waits"),
        "{record}"
    );
}

/// A change of an item, a record a page of a pull may hold: `item.scxml`,
/// its title and the source's time of change.
const PULLED_ITEM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item" sce:event-name="tracker.item">
  <datamodel>
    <data id="title" sce:type="string[32]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// A seam of one operation that pulls, `changes`, of the operation's
/// attributes `attributes` and its parameters `params`, which imports the
/// library's `pulled` and its outcome and the record `item`.
fn pulling(attributes: &str, params: &str) -> String {
    format!(
        r#"  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="event-schema" src="sce:std/journal/pulled.scxml" as="pulled"/>
  <sce:import kind="event-schema" src="item.scxml" as="item"/>
  <sce:operation name="changes" {attributes}>
{params}
  </sce:operation>"#
    )
}

/// The attributes of an operation that pulls as the library's record and
/// the page of `item` declare it.
const PULLS: &str = r#"result="record:pulled" waits="true" pull="true" page="item""#;

/// The parameters of an operation that pulls: the cursor first, then one of
/// the document's own.
const CURSOR_THEN_LIMIT: &str = r#"    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
    <sce:param name="limit" type="uint16"/>"#;

/// Write the seam `name` of `body` and the record `item.scxml` into `dir`.
fn with_item(dir: &Path, name: &str, body: &str) {
    std::fs::write(dir.join("item.scxml"), PULLED_ITEM).expect("write the record");
    std::fs::write(dir.join(format!("{name}.scxml")), seam(name, body)).expect("write the seam");
}

/// docs/adr/0243, D2: an operation that waits, answers the library's
/// `pulled`, takes the cursor first and names the records of its page is
/// accepted, and read with its page; an operation that does not pull is read
/// with none. Red if `read_pull` reads no page, or if `check_records`
/// refuses the record of a page, which no type of the seam names.
#[test]
fn an_operation_that_pulls_is_read_with_its_page() {
    let dir = tempfile::tempdir().expect("tempdir");
    let body = pulling(PULLS, CURSOR_THEN_LIMIT);
    with_item(dir.path(), "tracker", &body);
    let output = check(dir.path(), "tracker.scxml", &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let text = seam("tracker", &format!("{body}\n{PLAIN_OPERATION}"));
    let label = DocumentLabel {
        identifier: "tracker",
        diagnostic_label: "tracker.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .expect("the document parses")
        .expect("the forge entry point claims a seam");
    let ForgeDocument::Seam(m) = &parsed.document else {
        panic!("read as {:?}", parsed.document.kind());
    };
    let pages: Vec<(&str, Option<Vec<&str>>)> = m
        .operations
        .iter()
        .map(|op| {
            (
                op.name.as_str(),
                op.pull
                    .as_ref()
                    .map(|pull| pull.page.iter().map(String::as_str).collect()),
            )
        })
        .collect();
    assert_eq!(pages, [("changes", Some(vec!["item"])), ("tx", None)]);
}

/// docs/adr/0243, D2: each rule of a pull is refused at the operation, with
/// the attribute it reads and why: a pull that does not wait, `pull` spelled
/// other than `true` or `false`, a `page` on an operation that does not
/// pull, a pull of no page, a record its page names twice, a pull whose first
/// parameter is not the cursor, a cursor of another bound than the record's
/// `next`, a pull that answers another record than the library's, a page
/// that names that record, and a page of a record no import names. Red if
/// any is accepted, or refused for another reason (`read_pull` in the
/// seam reader, `check_pull` and `check_records` in `forge::seam`).
#[test]
fn each_rule_of_a_pull_is_refused_with_why() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cases: [(&str, String, &str, &str, &str); 10] = [
        (
            "not_waiting",
            pulling(
                r#"result="record:pulled" pull="true" page="item""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "true",
            "write waits=\"true\" beside it",
        ),
        (
            "spelled_as_a_number",
            pulling(
                r#"result="record:pulled" waits="true" pull="1" page="item""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "1",
            "`true` or `false`",
        ),
        (
            "page_without_a_pull",
            pulling(
                r#"result="record:pulled" waits="true" page="item""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "item",
            "write pull=\"true\" on an operation that pulls",
        ),
        (
            "no_page",
            pulling(
                r#"result="record:pulled" waits="true" pull="true""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "true",
            "names each record a change of its page may be",
        ),
        (
            "a_record_twice",
            pulling(
                r#"result="record:pulled" waits="true" pull="true" page="item item""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "item item",
            "'item' is named twice",
        ),
        (
            "no_cursor_first",
            pulling(
                PULLS,
                r#"    <sce:param name="limit" type="uint16"/>
    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>"#,
            ),
            "validation/attribute-rule-violated",
            "true",
            "the first parameter of an operation that pulls is the cursor",
        ),
        (
            "a_cursor_of_another_bound",
            pulling(
                PULLS,
                r#"    <sce:param name="cursor" type="bytes[journal_cursor=512]"/>"#,
            ),
            "validation/attribute-rule-violated",
            "true",
            "is of the type of `next`",
        ),
        (
            "another_record",
            pulling(
                r#"result="record:item" waits="true" pull="true" page="item""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "record:item",
            "answers the record sce:std/journal/pulled.scxml",
        ),
        (
            "a_page_of_the_pulled_record",
            pulling(
                r#"result="record:pulled" waits="true" pull="true" page="item pulled""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/attribute-rule-violated",
            "pulled",
            "`pulled` is the record",
        ),
        (
            "a_page_of_no_import",
            pulling(
                r#"result="record:pulled" waits="true" pull="true" page="item gone""#,
                CURSOR_THEN_LIMIT,
            ),
            "validation/invalid-attribute",
            "gone",
            "item",
        ),
    ];
    for (name, body, code, actual, says) in cases {
        with_item(dir.path(), name, &body);
        let (exit, record) = refusal(dir.path(), &format!("{name}.scxml")).expect(name);
        assert_eq!(exit, 3, "{name}: {record}");
        assert_eq!(record["code"], code, "{name}: {record}");
        assert_eq!(record["actual"], actual, "{name}: {record}");
        let message = record["message"].as_str().unwrap_or("");
        assert!(message.contains(says), "{name}: {record}");
    }
}
