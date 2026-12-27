# A store holds its servers to the values their deployment settles, ADR 0116

What a store keeps of persons is of one identity provider and of one claim, and a directory that is provisioned is of one
issuer and of the attributes that name a person and a group. A generated server now keeps those values in its store at
its first start and refuses to start over them with others (exit 78), until the configuration says which value the new one
`replaces`. A document of one's own marks such a value with `sce:settled="<name>"`. The SQLite store is of layout 27, which
a build before it refuses.

## Who it concerns

Whoever operates a generated server that is proved persons (`identity`) or serves `sce:std/scim/provider.scxml`; a host
with a membership store of its own, or with one that wraps another; and a host that writes a `Declaration` by hand.

## What to do

- Give two servers of one store one issuer: the endpoint's `issuer` and the `issuer` of `identity` are one value now.
- To change a value on purpose, stop every server of the store and state `"settled": {"<name>": {"replaces": "<the old
  value>"}}` in the configuration; whoever acts for a person signs in again. An endpoint for provisioning is not carried
  over so: it begins on an empty store (docs/SCE_SERVER_DEPLOY.md, section 2.8).
- Implement `MembershipStore::settle` and hold it to `a_settled_value_is_changed_by_its_own_before_it_is_used_and_by_name_after`
  and `a_settled_value_holds_while_a_fact_was_said_under_it` of the conformance kit; a store that wraps another passes the
  values on.
- Write `settled: &[]` in a `Declaration` that settles nothing.
- A host written by hand calls `MembershipStore::settle` itself before it serves; no root of its own does it.
- Before the update, see that nothing needs the build before it: it refuses the file once this one opened it.
