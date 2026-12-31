# A child machine is handed a decimal on Rust, ADR 0162

A `<param>` or a `namelist` name of an `<invoke type="scxml">` may hand the child's variable a `decimal(P, S)` or an
`optional<decimal(P, S)>` under `datamodel="sce-static"`, on Rust (docs/SCE_ACCEPTED_SUBSET.md, section 2.15, "Child
sessions"). The value is held to the variable's type as an `<assign>` to it is; one past it raises `error.execution`,
and the child starts with the value its `<data>` declares.

## Who it concerns

A document that hands a decimal to a child, which was refused as `scxml/static-datamodel-rule` before. A Rust host that
builds the `...InvokeParams` of a machine with a decimal variable: the struct has one more field for each.

## What to do

A document needs nothing. A Rust host that writes every field of such a struct adds the new one, or ends the literal with
`..Default::default()`.
