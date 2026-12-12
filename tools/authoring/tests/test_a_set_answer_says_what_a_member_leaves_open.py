"""A set that comes back `accepted` says what one of its members leaves open.

A statechart with a closed interface and the event-schemas it imports are
checked together, as a set. One schema can say that the specification does
not settle what its event carries: `sce:unresolved` on its `<datamodel>`. The
product accepts that, and a set answer that carried no `open` was the
silence `open` exists to end -- the owner reading it saw a finished design.

`validate_scxml_set` keeps the product's verdict and adds `open` and `next`,
read from the product's manifest and from nothing else, as `validate_scxml`
does for one document. A set that leaves nothing open has neither.

It asks the design-time lints of a set that holds a statechart (`--lint`), as
`validate_scxml` asks them of one document: the product holds a set to them
only under the flag, and an orphan state in a set came back `accepted` without
it. Over a set of forge documents alone the product refuses the flag, so it is
not asked there, and which documents are statecharts is read as the product
reads it, every kind its catalog lists asked of the product itself.
"""

from __future__ import annotations

import json
import pathlib
import tempfile
import unittest
from unittest import mock

from sce_author import verify
from sce_author.mcp import call_tool
from sce_author.verify import _default_codegen

STATECHART = """<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="job" initial="idle" datamodel="ecmascript"
       sce:interface="closed">
  <sce:import src="job_requested.scxml" kind="event-schema" as="Requested"/>
  <sce:import src="job_cancelled.scxml" kind="event-schema" as="Cancelled"/>
  <state id="idle">
    <transition event="job.requested" target="running"/>
  </state>
  <state id="running">
    <transition event="job.cancelled" target="idle"/>
  </state>
</scxml>
"""

NO_DATA = """<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="job_requested"
       sce:event-name="job.requested">
  <datamodel sce:payload="none"/>
</scxml>
"""

NOT_SETTLED = """<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="job_cancelled"
       sce:event-name="job.cancelled">
  <datamodel sce:unresolved="cancel-payload"
             sce:unresolved-reason="the specification does not say whether a cancellation names a reason"/>
</scxml>
"""


def validated_set(cancelled: str) -> dict:
    answer = call_tool("validate_scxml_set", {"documents_text": [
        {"name": "job.scxml", "text": STATECHART},
        {"name": "job_requested.scxml", "text": NO_DATA},
        {"name": "job_cancelled.scxml", "text": cancelled},
    ]})
    assert not answer.get("isError"), answer
    return json.loads(answer["content"][0]["text"])


@unittest.skipUnless(_default_codegen().exists(),
                     "the manifest is the product's; build sce-codegen first")
class ASetAnswerSaysWhatAMemberLeavesOpen(unittest.TestCase):
    def test_a_member_that_leaves_its_payload_open_makes_the_set_say_so(self):
        answer = validated_set(NOT_SETTLED)
        self.assertEqual("accepted", answer["verdict"])
        self.assertEqual(1, len(answer["open"]), answer["open"])
        self.assertIn("cancel-payload", answer["open"][0])
        self.assertIn("settle each item in `open`", answer["next"])

    def test_the_record_names_the_member_it_was_written_in(self):
        answer = validated_set(NOT_SETTLED)
        record = answer["manifest"]["unresolved"][0]
        self.assertEqual("job_cancelled.scxml", record["location"]["file"])

    def test_a_statechart_that_drops_its_closed_declaration_says_so(self):
        # The draft a check was got past by removing the declaration, every
        # import left where it was: the answer has to say the boundary is open.
        opened = STATECHART.replace('\n       sce:interface="closed">', '\n       >')
        self.assertNotEqual(STATECHART, opened)
        answer = call_tool("validate_scxml_set", {"documents_text": [
            {"name": "job.scxml", "text": opened},
            {"name": "job_requested.scxml", "text": NO_DATA},
            {"name": "job_cancelled.scxml", "text": NO_DATA.replace(
                "job_requested", "job_cancelled").replace(
                "job.requested", "job.cancelled")},
        ]})
        self.assertFalse(answer.get("isError"), answer)
        answer = json.loads(answer["content"][0]["text"])
        self.assertEqual("accepted", answer["verdict"])
        self.assertEqual(1, len(answer["open"]), answer["open"])
        self.assertIn("sce:interface=\"closed\"", answer["open"][0])
        self.assertIn("(Requested, Cancelled)", answer["open"][0])

    def test_a_set_whose_members_settle_everything_has_neither_field(self):
        settled = NOT_SETTLED.replace(
            'sce:unresolved="cancel-payload"\n             '
            'sce:unresolved-reason="the specification does not say whether a '
            'cancellation names a reason"',
            'sce:payload="none"')
        self.assertNotEqual(NOT_SETTLED, settled)
        answer = validated_set(settled)
        self.assertEqual("accepted", answer["verdict"])
        self.assertNotIn("open", answer)
        self.assertNotIn("next", answer)


NS = 'xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"'

CANCELLED = NO_DATA.replace("job_requested", "job_cancelled").replace(
    "job.requested", "job.cancelled")


class TheLintsAreAskedOfASetThatHoldsAStatechart(unittest.TestCase):
    """The arguments the set is checked with, with no product run: `--lint`
    when a document of the set is a statechart, and not over forge documents
    alone."""

    def asked(self, *texts: str) -> list:
        with tempfile.TemporaryDirectory() as tmp:
            # Named relative to where the product runs, as staged documents are.
            names = []
            for index, text in enumerate(texts):
                (pathlib.Path(tmp) / f"d{index}.scxml").write_text(text, encoding="utf-8")
                names.append(pathlib.Path(f"d{index}.scxml"))
            with mock.patch.object(verify, "_product_answer",
                                   return_value=("", "{}")) as product:
                verify.validate_scxml_set(names, cwd=pathlib.Path(tmp))
        return product.call_args.args[0]

    def test_a_set_with_a_statechart_asks_the_lints(self):
        self.assertIn("--lint", self.asked(NO_DATA, STATECHART))

    def test_a_set_of_forge_documents_alone_does_not(self):
        self.assertNotIn("--lint", self.asked(NO_DATA, CANCELLED))

    def test_a_kind_the_product_reads_as_a_statechart_is_one(self):
        component = NO_DATA.replace('sce:kind="event-schema"', 'sce:kind="test-component"')
        self.assertNotEqual(NO_DATA, component)
        self.assertIn("--lint", self.asked(CANCELLED, component))

    def test_a_kind_the_product_does_not_know_is_not_one(self):
        unknown = NO_DATA.replace('sce:kind="event-schema"', 'sce:kind="no-such-kind"')
        self.assertNotEqual(NO_DATA, unknown)
        self.assertNotIn("--lint", self.asked(CANCELLED, unknown))

    def test_a_text_that_is_not_xml_is_read_as_a_statechart(self):
        # The product hands it to the statechart parse, which reports it.
        self.assertIn("--lint", self.asked(CANCELLED, "<scxml"))


@unittest.skipUnless(_default_codegen().exists(),
                     "the verdicts are the product's; build sce-codegen first")
class ASetIsHeldToTheLintsOneDocumentIs(unittest.TestCase):
    def test_an_orphan_state_of_a_set_is_refused(self):
        orphan = STATECHART.replace("</scxml>", '  <state id="orphan"/>\n</scxml>')
        self.assertNotEqual(STATECHART, orphan)
        answer = call_tool("validate_scxml_set", {"documents_text": [
            {"name": "job.scxml", "text": orphan},
            {"name": "job_requested.scxml", "text": NO_DATA},
            {"name": "job_cancelled.scxml", "text": CANCELLED},
        ]})
        self.assertTrue(answer.get("isError"), answer)
        refused = json.loads(answer["content"][0]["text"])
        self.assertEqual("refused", refused["verdict"])
        self.assertIn("scxml/unreachable-state",
                      [record.get("code") for record in refused["diagnostics"]], refused)

    def test_a_set_of_forge_documents_alone_is_checked(self):
        answer = call_tool("validate_scxml_set", {"documents_text": [
            {"name": "job_requested.scxml", "text": NO_DATA},
            {"name": "job_cancelled.scxml", "text": CANCELLED},
        ]})
        self.assertFalse(answer.get("isError"), answer)
        self.assertEqual("accepted", json.loads(answer["content"][0]["text"])["verdict"])

    def test_every_kind_is_read_as_the_product_reads_it(self):
        """The product refuses `--lint` over a set that holds no statechart, and
        so says, for a document of each kind its catalog lists, whether it reads
        that kind as a statechart. `holds_a_statechart` has to agree on every
        one, or a set would be asked a flag the product refuses, or a statechart
        of a new kind would not be linted."""
        report, refusal = verify.kind_catalog()
        self.assertFalse(refusal, refusal)
        kinds = [kind["name"] for kind in json.loads(report)["catalog"]["kinds"]]
        read_as_statechart = []
        with tempfile.TemporaryDirectory() as tmp:
            for kind in kinds:
                with self.subTest(kind=kind):
                    document = pathlib.Path(tmp) / f"{kind}.scxml"
                    document.write_text(f'<scxml {NS} sce:kind="{kind}"/>\n', encoding="utf-8")
                    _, refused = verify._product_answer(
                        ["check", "--lint", "--document", str(document)], None,
                        answer="manifest", read=verify._json_line,
                        verdicts=("accepted", "refused"))
                    records = json.loads(refused)["diagnostics"] if refused else []
                    holds_none = any(
                        record.get("code") == "cli/usage"
                        and "--lint judges statecharts" in (record.get("message") or "")
                        for record in records)
                    self.assertEqual(not holds_none, verify.holds_a_statechart([document]),
                                     records)
                    if not holds_none:
                        read_as_statechart.append(kind)
        # Both answers were given, so the question was asked of the product.
        self.assertIn("statechart", read_as_statechart)
        self.assertLess(len(read_as_statechart), len(kinds))


if __name__ == "__main__":
    unittest.main()
