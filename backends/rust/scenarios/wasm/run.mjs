// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Replay every scenario of the Rust arm in a wasm32-unknown-unknown module, under
// Node.
//
//   node run.mjs <wasm-bindgen --target nodejs output dir> [pattern]
//
// A panic on that target stops the module and cannot be caught inside it, so each
// scenario gets an instance of its own: one failing scenario cannot take the
// others down, and the trap carries the panic message, which says why. The
// scenarios are the committed files (`sce-build/tests/fixtures/static_datamodel/
// scenarios/*.json`) that every backend replays; the module holds their text, and
// the directory is read here only to check that the module holds all of them.
//
// A machine of the Rust lane alone is replayed by no scenario; what it is held to
// is a check the module names (`machine_check_names`), run here as a scenario is,
// in an instance of its own (docs/adr/0165: the machine that keeps a router's
// table).
//
// The same module runs in Chrome through `run_chrome.mjs`, which is the host the
// web target actually has.

import { createRequire } from "node:module";
import path from "node:path";
import { heldMismatch, report } from "./scenarios.mjs";

const outDir = path.resolve(process.argv[2] ?? "");
const only = process.argv[3] ? new RegExp(process.argv[3]) : null;
const glue = path.join(outDir, "sce_rust_scenarios.js");
const require = createRequire(import.meta.url);

const table = require(glue);
const names = table.scenario_names().split(",").filter(Boolean);
const notYetLowered = table.scenarios_not_yet_lowered().split(",").filter(Boolean);
const checks = table.machine_check_names().split(",").filter(Boolean);

const mismatch = heldMismatch(names, notYetLowered);
if (mismatch) {
  console.log(mismatch);
  process.exit(2);
}

let pass = 0;
const failures = [];
const started = Date.now();
const selected = [
  ...names.map((name) => ({ name, check: false })),
  ...checks.map((name) => ({ name, check: true })),
].filter(({ name }) => !only || only.test(name));
for (const { name, check } of selected) {
  delete require.cache[require.resolve(glue)];
  const instance = require(glue);
  const original = console.error;
  const panics = [];
  console.error = (...args) => panics.push(args.join(" "));
  try {
    if (check) {
      instance.run_machine_check(name);
    } else {
      instance.run_scenario(name);
    }
    pass += 1;
  } catch (trap) {
    failures.push({
      name,
      trap: String(trap?.message ?? trap).split("\n")[0],
      panic: panics.join(" | ").replace(/\s+/g, " "),
    });
  } finally {
    console.error = original;
  }
}

process.exit(
  report({
    host: "node",
    selected: selected.length,
    pass,
    failures,
    seconds: (Date.now() - started) / 1000,
  }),
);
