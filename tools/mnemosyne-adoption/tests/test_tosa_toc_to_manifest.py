#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""
Regression tests for the TOSA specification -> Mnemosyne `tosa` workspace
converter (tools/mnemosyne-adoption/tosa_toc_to_manifest.py, ADR 0177 D3).

Layers:
  * UnitTests        — naming, parenting and classification against a fixed
                       fragment. No Mnemosyne dependency.
  * SnapshotTests    — the vendored v1.1.0 snapshot read against ADR 0177: the
                       admitted extensions are the three D2 names, the first
                       operator set of D4 is normative, and every section is
                       classified.
  * StoreLockstep    — the committed store holds exactly the sections, titles,
                       parents and classifications the converter derives, so a
                       rule edited without the store carried (or the reverse)
                       fails here rather than drifting silently.
  * ClosedLoopTest   — the manifest through the real `import-sections` and
                       `validate-code-refs`: the id policy survives Mnemosyne's
                       citation extractor whole. Skipped without the pinned CLI.

Run:  python3 -m unittest discover -s tools/mnemosyne-adoption/tests
"""

import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent

from _mnemosyne_bin import MNEMOSYNE_CLI, skip_reason  # noqa: E402

TOOL_DIR = HERE.parent
sys.path.insert(0, str(TOOL_DIR))

import tosa_toc_to_manifest as conv  # noqa: E402
from migrate_citations import MIGRATED_TOKEN_RE  # noqa: E402

SNAPSHOT = conv.DEFAULT_HTML
STORE = conv.STORE


def _table(rows):
    body = "".join(f"<tr><td>{r}</td><td>x</td></tr>" for r in rows)
    return (
        "<table><thead><tr><th>Profile/Extension</th><th>Mode</th></tr></thead>"
        f"<tbody>{body}</tbody></table>"
    )


FRAGMENT = (
    '<h1>TOSA 1.1.0 specification</h1>'
    '<div id="preamble"><p>TOSA Specification License</p></div>'
    '<h2 id="_introduction">1. Introduction</h2>'
    '<h3 id="_compliance">1.11. Compliance</h3>'
    '<h4 id="_integer_profile_compliance">1.11.2. Integer Profile Compliance</h4>'
    '<h5 id="_integer_precision_requirements">Integer Precision Requirements</h5>'
    '<p>Results must be exact.</p>'
    '<h2 id="_operators">2. Operators</h2>'
    '<h3 id="_type_conversion">2.13. Type Conversion</h3>'
    '<h4 id="_rescale">2.13.2. RESCALE</h4>'
    + _table(["PRO-INT", "EXT-INT16"])
    + '<h4 id="_sigmoid">2.13.9. SIGMOID</h4>'
    + _table(["PRO-FP", "EXT-BF16"])
    + '<h4 id="_argmin">2.13.10. ARGMIN</h4>'
    + _table(["EXT-ARGMIN and PRO-INT"])
    + '<h4 id="_gather">2.13.11. GATHER</h4>'
    + _table(["EXT-INT64 and PRO-INT or EXT-INT64 and PRO-FP", "PRO-INT or PRO-FP"])
    + '<h2 id="_appendix_b">6. Appendix B</h2>'
    '<h3 id="_profile_extensions">6.2. Profile Extensions</h3>'
    '<h4 id="_ext_int16_extension">6.2.2. EXT-INT16 extension</h4>'
    '<p>16-bit integer operations</p><p>Status: Complete</p><p>Compatible profiles: PRO-INT</p>'
    '<h4 id="_ext_argmin_extension">6.2.8. EXT-ARGMIN extension</h4>'
    '<p>Status: Experimental</p><p>Compatible profiles: PRO-INT, PRO-FP</p>'
    '<h4 id="_ext_bf16_extension">6.2.4. EXT-BF16 extension</h4>'
    '<p>Status: Complete</p><p>Compatible profiles: PRO-FP</p>'
)


def _by_id(sections):
    return {s["section_id"]: s for s in sections}


class UnitTests(unittest.TestCase):
    def setUp(self):
        self.sections, self.scanner = conv.convert(FRAGMENT)
        self.s = _by_id(self.sections)

    def test_numbered_label_drops_its_trailing_dot(self):
        self.assertEqual(self.s["tosa-2.13.2"]["title"], "RESCALE")
        self.assertEqual(self.s["tosa-2.13.2"]["parent_section"], "tosa-2.13")
        self.assertIsNone(self.s["tosa-2"]["parent_section"])

    def test_unnumbered_heading_is_its_parent_plus_its_anchor(self):
        sid = "tosa-1.11.2-integer-precision-requirements"
        self.assertEqual(self.s[sid]["title"], "Integer Precision Requirements")
        self.assertEqual(self.s[sid]["parent_section"], "tosa-1.11.2")

    def test_front_matter_is_no_section(self):
        for s in self.sections:
            self.assertNotIn("License", s["title"])
            self.assertNotIn("specification", s["title"])

    def test_anchor_map_keeps_the_release_anchor(self):
        amap = conv.to_anchor_map(self.sections)
        self.assertEqual(
            amap["tosa-2.13.2"]["anchor_url"],
            "https://arm.github.io/tosa-specification/releases/v1.1.0/#_rescale",
        )
        self.assertEqual(amap["tosa-2.13.2"]["source_revision"], "v1.1.0")

    def test_admitted_extensions_are_complete_and_pro_int(self):
        ext = conv.extension_sections(self.sections, self.scanner)
        self.assertEqual(conv.admitted_extensions(ext), frozenset({"EXT-INT16"}))

    def test_an_alternative_is_admissible_only_whole(self):
        admitted = frozenset({"EXT-INT16"})
        self.assertTrue(conv.admissible("PRO-INT or PRO-FP", admitted))
        self.assertTrue(conv.admissible("EXT-INT16", admitted))
        self.assertFalse(conv.admissible("EXT-ARGMIN and PRO-INT", admitted))
        self.assertFalse(conv.admissible("EXT-INT64 and PRO-INT or EXT-INT64 and PRO-FP", admitted))
        self.assertFalse(conv.admissible("DEDUCE-EXT", admitted))

    # Every heading of the fragment that no derived rule decides.
    CURATED = {
        sid: (conv.INFORMATIONAL, "fixture")
        for sid in ("tosa-1", "tosa-1.11", "tosa-1.11.2",
                    "tosa-1.11.2-integer-precision-requirements",
                    "tosa-2", "tosa-2.13", "tosa-6", "tosa-6.2")
    }

    def test_operator_and_extension_sections_are_derived(self):
        got = conv.classify(self.sections, self.scanner, curated=self.CURATED, overrides={})
        want = {
            "tosa-2.13.2": conv.NORMATIVE,       # PRO-INT row
            "tosa-2.13.9": conv.OUT_OF_SCOPE,    # floating point only
            "tosa-2.13.10": conv.OUT_OF_SCOPE,   # needs an Experimental extension
            "tosa-2.13.11": conv.NORMATIVE,      # "PRO-INT or PRO-FP"
            "tosa-6.2.2": conv.NORMATIVE,        # Complete, PRO-INT
            "tosa-6.2.8": conv.OUT_OF_SCOPE,     # Experimental
            "tosa-6.2.4": conv.OUT_OF_SCOPE,     # Complete, PRO-FP only
        }
        self.assertEqual({sid: got[sid][0] for sid in want}, want)

    def test_an_undecided_heading_is_refused_by_name(self):
        curated = dict(self.CURATED)
        del curated["tosa-6.2"]
        with self.assertRaises(conv.ClassificationError) as caught:
            conv.classify(self.sections, self.scanner, curated=curated, overrides={})
        self.assertIn("'tosa-6.2'", str(caught.exception))

    def test_a_curated_id_the_snapshot_lacks_is_refused(self):
        curated = dict(self.CURATED, **{"tosa-9.9": (conv.INFORMATIONAL, "fixture")})
        with self.assertRaises(conv.ClassificationError) as caught:
            conv.classify(self.sections, self.scanner, curated=curated, overrides={})
        self.assertIn("'tosa-9.9'", str(caught.exception))

    def test_an_override_must_name_an_operator_section(self):
        with self.assertRaises(conv.ClassificationError):
            conv.classify(self.sections, self.scanner, curated=self.CURATED,
                          overrides={"tosa-6.2": (conv.OUT_OF_SCOPE, "fixture")})

    def test_content_under_an_out_of_scope_heading_inherits_it(self):
        curated = dict(self.CURATED)
        curated["tosa-1.11.2"] = (conv.OUT_OF_SCOPE, "fixture reason")
        del curated["tosa-1.11.2-integer-precision-requirements"]
        got = conv.classify(self.sections, self.scanner, curated=curated, overrides={})
        self.assertEqual(
            got["tosa-1.11.2-integer-precision-requirements"][0], conv.OUT_OF_SCOPE
        )


@unittest.skipUnless(SNAPSHOT.exists(), "vendored TOSA snapshot missing")
class SnapshotTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sections, cls.scanner = conv.convert(SNAPSHOT.read_text(encoding="utf-8"))
        cls.s = _by_id(cls.sections)
        cls.coverage = conv.classify(cls.sections, cls.scanner)

    def test_admitted_extensions_are_the_three_adr_0177_d2_names(self):
        ext = conv.extension_sections(self.sections, self.scanner)
        self.assertEqual(
            conv.admitted_extensions(ext),
            frozenset({"EXT-INT16", "EXT-INT4", "EXT-DOUBLEROUND"}),
        )

    def test_the_first_operator_set_of_adr_0177_d4_is_normative(self):
        first = {
            "tosa-2.14.1": "CONST", "tosa-2.3.9": "MATMUL", "tosa-2.5.1": "ADD",
            "tosa-2.13.2": "RESCALE", "tosa-2.4.1": "CLAMP", "tosa-2.10.3": "RESHAPE",
            "tosa-2.3.1": "ARGMAX", "tosa-2.14.2": "IDENTITY",
        }
        for sid, title in first.items():
            self.assertEqual(self.s[sid]["title"], title, sid)
            self.assertEqual(self.coverage[sid][0], conv.NORMATIVE, sid)

    def test_floating_point_and_experimental_operators_are_out_of_scope(self):
        for sid, title in {
            "tosa-2.4.3": "SIGMOID", "tosa-2.3.8": "FFT2D",
            "tosa-2.3.2": "ARGMIN", "tosa-2.3.10": "MATMUL_T", "tosa-2.17.1": "VARIABLE",
            "tosa-2.16.1": "COND_IF", "tosa-2.15.1": "CUSTOM",
        }.items():
            self.assertEqual(self.s[sid]["title"], title, sid)
            self.assertEqual(self.coverage[sid][0], conv.OUT_OF_SCOPE, sid)

    def test_every_section_is_classified_with_a_reason(self):
        self.assertEqual(set(self.coverage), set(self.s))
        for sid, (expectation, reason) in self.coverage.items():
            self.assertIn(expectation, (conv.NORMATIVE, conv.OUT_OF_SCOPE, conv.INFORMATIONAL))
            self.assertTrue(reason.strip(), sid)

    def test_ids_are_unique_and_parents_resolve(self):
        ids = [s["section_id"] for s in self.sections]
        self.assertEqual(len(ids), len(set(ids)))
        for s in self.sections:
            if s["parent_section"]:
                self.assertIn(s["parent_section"], self.s, s["section_id"])

    def test_every_id_is_read_whole_by_the_existence_gate(self):
        # The token pattern the ledger-existence sweep reads; an id it cut short
        # would be checked as a different, absent id.
        for sid in self.s:
            m = MIGRATED_TOKEN_RE.fullmatch(f"§{sid}")
            self.assertIsNotNone(m, sid)
            self.assertEqual(f"{m.group('ns')}-{m.group('leaf')}", sid)


@unittest.skipUnless(SNAPSHOT.exists() and STORE.exists(), "TOSA snapshot or store missing")
class StoreLockstep(unittest.TestCase):
    def test_the_store_holds_what_the_converter_derives(self):
        sections, scanner = conv.convert(SNAPSHOT.read_text(encoding="utf-8"))
        coverage = conv.classify(sections, scanner)
        store = json.loads(STORE.read_text(encoding="utf-8"))["sections"]
        expectations = conv.store_expectations(STORE)
        self.assertEqual(set(store), {s["section_id"] for s in sections})
        drift = []
        for s in sections:
            held = store[s["section_id"]]
            want = {
                "title": s["title"],
                "parent_section": s["parent_section"],
                "parent_doc": conv.PARENT_DOC,
            }
            for field, value in want.items():
                if held.get(field) != value:
                    drift.append(f"{s['section_id']}.{field}: store {held.get(field)!r}, derived {value!r}")
            if expectations[s["section_id"]] != coverage[s["section_id"]][0]:
                drift.append(
                    f"{s['section_id']}.coverage_expectation: store "
                    f"{expectations[s['section_id']]!r}, derived {coverage[s['section_id']][0]!r}"
                )
        self.assertEqual(
            drift, [],
            "the tosa store and tosa_toc_to_manifest.py disagree; carry the "
            "classification with --apply-coverage --cli <pinned mnemosyne-cli>",
        )


@unittest.skipUnless(MNEMOSYNE_CLI, skip_reason())
@unittest.skipUnless(SNAPSHOT.exists(), "vendored TOSA snapshot missing")
class ClosedLoopTest(unittest.TestCase):
    def test_cited_ids_survive_the_extractor_whole(self):
        sections, _ = conv.convert(SNAPSHOT.read_text(encoding="utf-8"))
        manifest = conv.to_manifest(sections)
        sample = [
            "tosa-2.13.2", "tosa-1.11.2-integer-precision-requirements",
            "tosa-2.10.3", "tosa-6.2.15", "tosa-4.7.5",
        ]
        ids = {e["section_id"] for e in manifest}
        for sid in sample:
            self.assertIn(sid, ids)
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "src").mkdir()
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "mnemosyne.toml").write_text(
                "[workspace]\n\n[atomic]\n"
                'sidecar_path = ".atomic/workspace.atomic.json"\n\n'
                "[plugins.set_equality_validator]\n"
                'paths = ["src/"]\nseverity_missing = "warn"\nseverity_binding = "warn"\n'
                'comment_only = true\nsection_namespace = "tosa"\n',
                encoding="utf-8",
            )
            subprocess.run(
                [MNEMOSYNE_CLI, "import-sections", "--manifest", "manifest.json"],
                cwd=root, check=True, capture_output=True,
            )
            (root / "src" / "cite.rs").write_text(
                "\n".join(f"// cite §{sid}" for sid in sample) + "\n", encoding="utf-8"
            )
            out = subprocess.run(
                [MNEMOSYNE_CLI, "validate-code-refs", "--json"],
                cwd=root, check=True, capture_output=True, text=True,
            )
            report = json.loads(out.stdout)
            missing = {
                v["entry_id"]
                for v in report.get("violations", [])
                if v.get("kind") == "section_missing"
            }
            self.assertEqual(missing, set(), f"extractor truncated or missed ids: {missing}")


if __name__ == "__main__":
    unittest.main()
