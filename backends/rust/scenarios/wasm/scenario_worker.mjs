// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// One scenario of the Rust arm, replayed in a dedicated worker of the page
// (`page.html`) in Chrome, or one check of a machine no scenario replays.
//
// The page sends the module it compiled once, the scenario's name and whether the
// name is a check's; this instantiates that module, replays the scenario or runs
// the check, and posts back what happened. A worker has a module map of its own,
// so the glue's state and the instance it holds are this worker's alone, and the
// page ends the worker once it has answered, which releases the instance and its
// memory with it.

import init, { run_machine_check, run_scenario } from "./pkg/sce_rust_scenarios.js";

self.onmessage = async ({ data: { module, name, check } }) => {
  const panics = [];
  // The panic hook in the module writes the message to console.error, which is
  // the whole of why a scenario failed.
  console.error = (...args) => panics.push(args.join(" "));
  try {
    await init({ module_or_path: module });
    if (check) {
      run_machine_check(name);
    } else {
      run_scenario(name);
    }
    self.postMessage({ name, pass: true });
  } catch (trap) {
    self.postMessage({
      name,
      pass: false,
      trap: String(trap?.message ?? trap).split("\n")[0],
      panic: panics.join(" | ").replace(/\s+/g, " "),
    });
  }
};

// A module the worker cannot receive is the page's fault and not the scenario's.
self.onmessageerror = () => {
  self.postMessage({ error: "the worker could not read the compiled module the page sent it" });
};
