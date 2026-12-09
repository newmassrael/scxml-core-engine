"""The reports of a ledger's check and of its carry to a revision say what their schema files say.

`check-ledger --json` and `carry-ledger --json` print what a host reads to show an owner where the paragraphs of a
divided document went and what a revision asks of them (ADR 0040), so something outside this tool reads them by
their schemas alone (SCE_WIRE_CONTRACTS.md). Every report the tools write is put to its schema, and each schema is
shown refusing what the tools never write, one member of a report they wrote changed at a time.
"""

from __future__ import annotations

import copy
import json
import pathlib
import unittest

import jsonschema

from sce_author import carry, ledger
from sce_author.carry import carry_ledger
from sce_author.extraction import Block, Extraction, Place
from sce_author.ledger import LEFT_OUT, NEW, SPEC, Allotment, Destination, Ledger, check_ledger

SCHEMAS = pathlib.Path(__file__).resolve().parents[1] / "schema"
LEDGER = json.loads((SCHEMAS / "ledger.v1.schema.json").read_text(encoding="utf-8"))
REPORT = json.loads((SCHEMAS / "ledger-report.v1.schema.json").read_text(encoding="utf-8"))
CARRIED = json.loads((SCHEMAS / "carry-report.v1.schema.json").read_text(encoding="utf-8"))


def valid(schema: dict, wire: object) -> bool:
    try:
        jsonschema.validate(wire, schema)
    except jsonschema.ValidationError:
        return False
    return True


def document(*rows: tuple[str, str]) -> Extraction:
    """An extraction of (kind, text) rows, numbered in order: `b1`, `b2`, ..."""
    return Extraction("plain", "1", "spec.md", tuple(
        Block(f"b{number}", kind, text, Place("spec.md", ordinal=number),
              **({"level": 1} if kind == "heading" else {}))
        for number, (kind, text) in enumerate(rows, 1)))


LAMP = Destination(SPEC, spec="lamp-1")
FAN = Destination(NEW, title="Fan")
OUT = Destination(LEFT_OUT)

OLD = document(
    ("paragraph", "Cover page, confidential."),
    ("heading", "Lamp"),
    ("paragraph", "The lamp is on while the supply is present."),
    ("paragraph", "It turns off after five seconds."),
    ("heading", "Fan"),
    ("paragraph", "The fan runs above 40 degrees."),
    ("paragraph", "The fan stops below 30 degrees."),
)
# The revision adds a paragraph where none stood (fresh), changes one where one stood (changed) and drops the
# last with nothing in its place (gone), beside what it carries.
NEW_DOCUMENT = document(
    ("paragraph", "Cover page, confidential."),
    ("paragraph", "Revision 2 of the document."),
    ("heading", "Lamp"),
    ("paragraph", "The lamp is on while the supply is present."),
    ("paragraph", "It turns off after fifty seconds."),
    ("heading", "Fan"),
    ("paragraph", "The fan runs above 40 degrees."),
)


# The document the check counts: the old one and an empty row with no words, which a spec can be given and
# still have nothing.
CHECKED = Extraction("plain", "1", "spec.md", OLD.blocks + (
    Block("b8", "table", "|  |", Place("spec.md", ordinal=8), cells=(("",),)),))


def whole_ledger(extraction: Extraction = OLD) -> Ledger:
    return Ledger(extraction.revision(), (
        Allotment(LAMP, ("b2", "b3", "b4")),
        Allotment(FAN, ("b5", "b6", "b7")),
        Allotment(OUT, ("b1",), "the cover"),
    ))


def partial_ledger() -> Ledger:
    """A ledger of `CHECKED` that leaves paragraphs unplaced, shares one, contradicts one and gives a spec nothing."""
    return Ledger(CHECKED.revision(), (
        Allotment(LAMP, ("b2", "b3", "b6")),
        Allotment(Destination(SPEC, spec="fan-2"), ("b1", "b6")),
        Allotment(Destination(NEW, title="Empty"), ("b8",)),
        Allotment(OUT, ("b1",), ""),
    ))


class TheSchemasSayWhatTheCodeDoes(unittest.TestCase):
    def test_each_report_schema_is_a_schema_and_says_its_status_as_its_producer_does(self):
        for schema, module in ((REPORT, ledger), (CARRIED, carry)):
            jsonschema.Draft202012Validator.check_schema(schema)
            self.assertEqual(schema["x-sce-schema-status"], module.SCHEMA_STATUS)
        self.assertEqual(CARRIED["properties"]["v"]["const"], carry.SCHEMA_VERSION)

    def test_a_destination_is_the_ledgers_own_in_both_reports(self):
        # A destination the ledger's schema takes and a report's refuses is one the screen can save and no report
        # can show: the reports hold the ledger's own definition, word for word.
        for schema in (REPORT, CARRIED):
            self.assertEqual(LEDGER["$defs"]["destination"], schema["$defs"]["destination"])


class EveryReportTheToolsWriteValidatesAgainstItsSchema(unittest.TestCase):
    def test_every_report_the_tools_write_validates_against_its_schema(self):
        complete = check_ledger(CHECKED, whole_ledger(CHECKED)).to_dict()
        incomplete = check_ledger(CHECKED, partial_ledger()).to_dict()
        carried = carry_ledger(OLD, whole_ledger(), NEW_DOCUMENT)
        # The reports reach every member the schemas describe: a complete and an incomplete count, and a carry
        # with a changed, a fresh and a gone paragraph.
        self.assertTrue(complete["complete"])
        self.assertFalse(incomplete["complete"])
        self.assertTrue(incomplete["unplaced"] and incomplete["contradicting"] and incomplete["shared"])
        self.assertTrue(incomplete["empty"])
        wire = carried.to_dict()
        self.assertTrue(wire["changed"] and wire["fresh"] and wire["gone"])
        for name, schema, report in (("complete", REPORT, complete), ("incomplete", REPORT, incomplete),
                                     ("carried", CARRIED, wire),
                                     ("the draft", LEDGER, carried.ledger.to_dict())):
            with self.subTest(name):
                jsonschema.validate(report, schema)
        # What the command prints is the same text, read back.
        self.assertTrue(valid(REPORT, json.loads(json.dumps(incomplete, sort_keys=True))))


class EachReportSchemaRefusesWhatTheToolsDoNotWrite(unittest.TestCase):
    def changed(self, schema: dict, good: dict, cases: dict) -> None:
        self.assertTrue(valid(schema, good), "the control the cases change must itself be valid")
        for name, change in cases.items():
            wire = copy.deepcopy(good)
            change(wire)
            with self.subTest(name):
                self.assertFalse(valid(schema, wire), "the schema accepts what the tools never write")

    def test_the_ledger_report_schema_rejects_what_the_check_does_not_write(self):
        good = check_ledger(CHECKED, partial_ledger()).to_dict()
        left_out = next(i for i, d in enumerate(good["destinations"]) if d["to"]["kind"] == LEFT_OUT)
        spec = next(i for i, d in enumerate(good["destinations"]) if d["to"]["kind"] == SPEC)
        self.changed(REPORT, good, {
            "a missing count": lambda w: w.pop("words"),
            "a negative count": lambda w: w.update(in_specs=-1),
            "completeness as a word": lambda w: w.update(complete="no"),
            "an extraction that is not a revision": lambda w: w.update(extraction="short"),
            "a block with no id": lambda w: w["unplaced"].append(""),
            "a block twice": lambda w: w.update(shared=["b6", "b6"]),
            "a member nobody defined": lambda w: w.update(colour="red"),
            "a left-out count with no reason": lambda w: w["destinations"][left_out].pop("reason"),
            "a reason for a spec": lambda w: w["destinations"][spec].update(reason="why"),
            "an allotment of no block": lambda w: w["destinations"][spec].update(blocks=0),
            "a destination of a kind nobody defined":
                lambda w: w["destinations"][spec].update(to={"kind": "elsewhere"}),
        })

    def test_the_carry_report_schema_rejects_what_the_carry_does_not_write(self):
        good = carry_ledger(OLD, whole_ledger(), NEW_DOCUMENT).to_dict()
        self.changed(CARRIED, good, {
            "another version": lambda w: w.update(v=2),
            "a missing count": lambda w: w.pop("carried"),
            "a draft named by something that is not a revision": lambda w: w.update(ledger="short"),
            "a changed paragraph with no old one": lambda w: w["changed"][0].pop("from_block"),
            "a gone paragraph with no id": lambda w: w["gone"][0].update(block=""),
            "a fresh paragraph twice": lambda w: w.update(fresh=w["fresh"] * 2),
            "an empty reason written out": lambda w: w["gone"][0]["was"].append({"to": {"kind": "left-out"},
                                                                                  "reason": ""}),
            "a reason for a spec": lambda w: w["gone"][0]["was"].append({"to": {"kind": "spec", "spec": "lamp-1"},
                                                                         "reason": "why"}),
            "a member nobody defined": lambda w: w.update(colour="red"),
        })


if __name__ == "__main__":
    unittest.main()
