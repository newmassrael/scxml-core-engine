// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The browser's Interpreter agrees with the generated backends on the scenarios
// they all replay.
//
// Why: the visualizer runs a `sce-static` statechart by lowering it
// (`SceBuildWasm.lowerForInterpreter`, the codegen WASM) and handing the result
// to the C++ engine built for the browser (`InteractiveTestRunner`). Every other
// lane that replays the scenario corpus under
// `sce-build/tests/fixtures/static_datamodel/scenarios/` runs a native binary;
// none runs THIS pair — the lowering as the page calls it, on the engine as the
// page loads it — so a change that broke only the browser's path (the sibling
// fetch, the document set, the WASM build of the engine) would pass them all.
// The expected values are the corpus's, derived from the documents and not
// observed from any backend.
//
// ⚠ What it cannot replay is skipped by NAME, with the reason, and counted: a
// scenario that needs time, a dispatcher for what the machine sends, an `invoke`
// or a host this runner has none of would fail here for a reason that says
// nothing about the lowering. The replayed and skipped counts are printed and the
// replayed count has a floor, so a comparison that quietly stopped being made
// shows as a number that fell and not as a green run.
//
// What the lowering does not spell yet is not decided here: a machine the lowering
// refuses with `generate/unsupported-feature`, the code of the product's own
// diagnostic, is skipped as not yet lowered by the Interpreter, which is the rule
// tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp holds
// the native Interpreter to (the scenarios of such machines are listed in
// `NOT_YET_LOWERED`, a_static_datamodel_holds_every_variable_to_a_type.rs), and so
// is a machine that prints, refused with `codegen/text-codec-not-served`. Any
// other refusal is a failure.
//
// Usage: node web/visualizer/measure/scenario-replay.js [scenario.json ...]
// Without arguments, every scenario under the shared fixture directory.

'use strict';

const fs = require('fs');
const path = require('path');
const { isDeepStrictEqual } = require('util');

const ROOT = path.resolve(__dirname, '..');
const REPO = path.resolve(ROOT, '..', '..');
const FIXTURES = path.join(REPO, 'sce-build', 'tests', 'fixtures', 'static_datamodel');

/**
 * The fewest scenarios a full run must replay: 31 of the 56 when the lane was
 * added (2026-10-13), the rest skipped by name below. It rises as the runner
 * learns more of the vocabulary and is lowered only by a decision that names
 * what stopped being replayed.
 *
 * 46 of the 104 (2026-11-12): the 46 it replayed before, less `static_lift_list`,
 * which the lowering refuses as not yet lowered, and with `static_union`, whose
 * union the lowering spells and which a pattern kept here had skipped as though it
 * did not. `static_forge_calls`, which a pattern for its imported transforms had
 * skipped, is skipped now by the lowering's own refusal of them.
 */
const MIN_REPLAYED = 46;

/** The `expect` members this runner can judge. */
const JUDGED = new Set(['state', 'configuration', 'variables', 'ended']);

/**
 * The code of the product's diagnostic for a construct a backend has no lowering
 * of yet (SCE_ERROR_CONTRACT.md): the one refusal that is not a failure here.
 */
const NOT_YET_LOWERED = 'generate/unsupported-feature';

/**
 * The code of the product's diagnostic for a text codec, a print or a lift by a
 * codec's grammar, whose printer and reader Rust's runtime alone holds
 * (docs/adr/0185, D8; docs/adr/0163, D12): a refusal by name of what the
 * Interpreter does not serve, and not a failure here either.
 */
const TEXT_CODEC_NOT_SERVED = 'codegen/text-codec-not-served';

/**
 * Elements that make a machine need more than this runner is given. What the
 * lowering does not spell is not listed: the lowering says so itself
 * (`NOT_YET_LOWERED`).
 */
const NEEDS = [
    [/<invoke\b/, 'an <invoke>: a child session needs a dispatcher'],
    [/<send\b/, 'a <send>: the runner wires no dispatcher for what a machine sends'],
    [/<sce:action\b/, 'a host action: the runner is given no host'],
];

/**
 * The largest magnitude of an integer the Interpreter's data model holds exactly, a
 * Number's 2^53 - 1 (docs/SCE_ACCEPTED_SUBSET.md). A scenario states its integers within
 * it, the range every lane holds; a step that expects one past it holds the generated
 * backends to a 64-bit value this engine fails `unrepresentable` for, which is its own
 * answer and is pinned by the native Interpreter's own case
 * (`ACodeBitsWordPastTheDataModelFailsTheAssignmentItLeavesTheCallFor`), not here.
 */
const LARGEST_HELD_INTEGER = 9007199254740991n;

/**
 * Whether `value` states an integer past +-(2^53 - 1) anywhere in it: a JSON integer, or
 * the text of the digits a scenario writes a 64-bit integer as.
 */
function statesAnIntegerPastTheDataModel(value) {
    if (typeof value === 'number') return Number.isInteger(value) && !Number.isSafeInteger(value);
    if (typeof value === 'string') {
        if (!/^-?[0-9]+$/.test(value)) return false;
        const n = BigInt(value);
        return n > LARGEST_HELD_INTEGER || n < -LARGEST_HELD_INTEGER;
    }
    if (Array.isArray(value)) return value.some(statesAnIntegerPastTheDataModel);
    if (value !== null && typeof value === 'object') {
        return Object.values(value).some(statesAnIntegerPastTheDataModel);
    }
    return false;
}

/** Why a scenario cannot be replayed here, or null when it can. */
function whyNot(scenario, document) {
    for (const [pattern, why] of NEEDS) {
        if (pattern.test(document)) return why;
    }
    for (const step of scenario.steps) {
        if ('advance_ms' in step || 'advance_us' in step) {
            return 'a step that waits: the runner has no clock to move on';
        }
        for (const key of Object.keys(step.expect || {})) {
            if (!JUDGED.has(key)) return `an expectation of \`${key}\`, which this runner cannot observe`;
        }
        if (statesAnIntegerPastTheDataModel(step.expect || {})) {
            return 'a step that expects an integer past +-(2^53 - 1), which the data model does not hold';
        }
    }
    return null;
}

/**
 * The wire's text of the bytes `digits` writes, two hexadecimal digits a byte, either
 * case: each byte the character of that code point, as a machine's wire writes a byte
 * string (docs/SCE_ACCEPTED_SUBSET.md §2.18, "A replay scenario"). Digits that are not
 * two a byte are refused: the vocabulary refuses the scenario (`bytes-hex`), and a
 * replay that went on would hold the machine to a value nobody meant.
 */
function wireText(digits) {
    if (!/^(?:[0-9a-fA-F]{2})*$/.test(digits)) {
        throw new Error(JSON.stringify(digits) + ' is no byte string written two hexadecimal digits a byte');
    }
    let text = '';
    for (let at = 0; at < digits.length; at += 2) {
        text += String.fromCharCode(parseInt(digits.slice(at, at + 2), 16));
    }
    return text;
}

/**
 * `value` with every byte string in it, an object whose one member is `hex` (written
 * `{"hex": "<digits>"}`), written as the machine's wire writes one (`wireText`).
 */
function bytesAsWire(value) {
    if (Array.isArray(value)) return value.map(bytesAsWire);
    if (value === null || typeof value !== 'object') return value;
    const keys = Object.keys(value);
    if (keys.length === 1 && keys[0] === 'hex') {
        if (typeof value.hex !== 'string') throw new Error("a byte string's hex is a text of hexadecimal digits");
        return wireText(value.hex);
    }
    return Object.fromEntries(keys.map((key) => [key, bytesAsWire(value[key])]));
}

/**
 * `scenario` as a replay reads it: every byte string it states outside its
 * `deployment`, the text of a configuration file the machine's own reader reads,
 * written as the machine's wire writes one.
 */
function asReplayed(scenario) {
    return Object.fromEntries(Object.entries(scenario).map(
        ([key, member]) => [key, key === 'deployment' ? member : bytesAsWire(member)]));
}

/** A list the engine returns, whether it is an array or an embind vector. */
function listOf(value) {
    if (Array.isArray(value)) return value;
    const out = [];
    for (let i = 0; i < value.size(); i++) out.push(value.get(i));
    return out;
}

/** Run the queued events to rest: a microstep each, until none is queued. */
function settle(runner) {
    for (let i = 0; i < 1000 && runner.hasQueuedEvents(); i++) runner.stepForward();
}

/** A variable of the running machine as the JSON the script engine writes. */
function variable(runner, name) {
    const text = runner.evaluateExpression(`JSON.stringify(${name})`);
    return text === '' ? null : JSON.parse(text);
}

/**
 * Whether the variable `got`, as the script engine writes it, is the value `want` a
 * scenario states. A 64-bit integer is written in a scenario as its decimal digits,
 * because a JSON number holds no more than 53 bits, and the engine holds it as a
 * number: the two are the same value when the number's digits are the string, as
 * every other lane that replays the scenarios reads them. Records and lists are
 * compared member by member; nothing else is loosened.
 */
function sameValue(got, want) {
    if (typeof got === 'number' && typeof want === 'string' && /^-?\d+$/.test(want)) {
        return Number.isSafeInteger(got) && String(got) === want;
    }
    if (Array.isArray(want)) {
        return Array.isArray(got) && got.length === want.length
            && want.every((member, i) => sameValue(got[i], member));
    }
    if (want !== null && typeof want === 'object') {
        if (got === null || typeof got !== 'object' || Array.isArray(got)) return false;
        const names = Object.keys(want);
        return Object.keys(got).length === names.length
            && names.every((name) => name in got && sameValue(got[name], want[name]));
    }
    return isDeepStrictEqual(got, want);
}

/** The innermost distinct frames of what was thrown, at most twenty, for a failure's report. */
function framesOf(thrown) {
    if (!(thrown instanceof Error) || !thrown.stack) return [];
    const frames = thrown.stack.split('\n').slice(1).map((line) => line.trim());
    return [...new Set(frames)].slice(0, 20).map((frame) => `  ${frame}`);
}

/** The first line of what was thrown: an Error's message, or the text of anything else. */
function firstLine(thrown) {
    const text = thrown instanceof Error ? thrown.message : String(thrown);
    return text.split('\n')[0];
}

/** The documents beside `document`, answered from the fixture directory. */
function siblingFromFixtures(name) {
    const file = path.join(FIXTURES, name);
    return fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null;
}

/**
 * The text of the document a scenario is of. A scenario names its machine by a file of the
 * fixture directory, or, when the machine is a standard document, by the name the library
 * gives it (`sce:std/shared/record_list`), which is the file of that path under `stdlib`.
 */
function documentOf(scenario) {
    const standard = 'sce:std/';
    const file = scenario.machine.startsWith(standard)
        ? path.join(REPO, 'stdlib', `${scenario.machine.slice(standard.length)}.scxml`)
        : path.join(FIXTURES, `${scenario.machine}.scxml`);
    return fs.readFileSync(file, 'utf8');
}

/**
 * The failures of one scenario on the documents `lowered` of its machine, as
 * sentences; empty when it holds.
 *
 * A step that restores the machine from a saved state (`restore`, docs/adr/0045)
 * is carried on by the same machine: the Interpreter keeps no saved state, so
 * what the restore holds the generated backends to, that the state is read back,
 * is theirs, and the event the step delivers and what it expects after it are
 * held here, as AUnionIsReadBuiltWrittenAndLiftedAsTheWireObject carries the
 * union's on the native Interpreter.
 */
function replay(Module, lowered, scenario) {
    const runner = new Module.InteractiveTestRunner();
    const failures = [];
    try {
        if (!runner.loadSCXML(lowered[0].text, false)) return ['the engine did not load the lowered document'];
        if (!runner.initialize()) return ['the engine did not start the lowered document'];
        scenario.steps.forEach((step, n) => {
            const at = `step ${n}${step.note ? ` (${step.note})` : ''}`;
            if ('event' in step) {
                runner.raiseEvent(step.event, 'data' in step ? JSON.stringify(step.data) : '');
                settle(runner);
            }
            const expect = step.expect || {};
            const active = listOf(runner.getActiveStates());
            if (expect.ended) {
                if (!runner.isInFinalState()) failures.push(`${at}: the machine did not end in a top-level <final>`);
                return;
            }
            if ('state' in expect && !active.includes(expect.state)) {
                failures.push(`${at}: the active states ${JSON.stringify(active)} do not hold \`${expect.state}\``);
            }
            if ('configuration' in expect) {
                const want = [...expect.configuration].sort();
                const got = [...active].sort();
                if (!isDeepStrictEqual(want, got)) {
                    failures.push(`${at}: the active states are ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
                }
            }
            for (const [name, want] of Object.entries(expect.variables || {})) {
                const got = variable(runner, name);
                if (!sameValue(got, want)) {
                    failures.push(`${at}: variable \`${name}\` is ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
                }
            }
        });
    } finally {
        if (typeof runner.delete === 'function') runner.delete();
    }
    return failures;
}

async function main(files) {
    // Enough frames that a recursion shows its cycle and what entered it, not
    // only the ten innermost copies of one frame V8 keeps by default.
    Error.stackTraceLimit = 200;
    const Module = await require(path.join(ROOT, 'visualizer.js'))();
    const rust = await import(path.join(ROOT, 'wasm', 'sce_build.js'));
    rust.initSync({ module: fs.readFileSync(path.join(ROOT, 'wasm', 'sce_build_bg.wasm')) });
    // The wrapper the page loads, on the module this harness initialised.
    const SceBuildWasm = require(path.join(ROOT, 'sce-build-wasm.js'));
    SceBuildWasm.provide(rust);

    let replayed = 0;
    let failed = 0;
    const skipped = [];
    const carried = [];
    for (const file of files) {
        const scenario = asReplayed(JSON.parse(fs.readFileSync(file, 'utf8')));
        const document = documentOf(scenario);
        const why = whyNot(scenario, document);
        if (why) {
            skipped.push(`${scenario.machine}: ${why}`);
            continue;
        }
        let failures;
        try {
            const lowered = await SceBuildWasm.lowerForInterpreter(
                document, scenario.machine, async (name) => siblingFromFixtures(name));
            try {
                failures = replay(Module, lowered, scenario);
            } catch (e) {
                // The frames say where: a message alone ("Maximum call stack size
                // exceeded") names no site, and the run that showed it is gone.
                failures = [`could not be replayed: ${firstLine(e)}`, ...framesOf(e)];
            }
        } catch (e) {
            // `lowerForInterpreter` throws an Error, whose `code` is the product's
            // when the product refused the document.
            if (e.code === NOT_YET_LOWERED) {
                skipped.push(`${scenario.machine}: not yet lowered by the Interpreter: ${e.message}`);
                continue;
            }
            if (e.code === TEXT_CODEC_NOT_SERVED) {
                skipped.push(`${scenario.machine}: a text codec the Interpreter does not serve: ${e.message}`);
                continue;
            }
            failures = [`could not be lowered${e.code ? ` (${e.code})` : ''}: ${firstLine(e)}`];
        }
        const restores = scenario.steps.filter((step) => step.restore).length;
        if (restores > 0) {
            carried.push(`${scenario.machine}: ${restores} step(s) restoring the machine, carried on by the same one`);
        }
        replayed++;
        if (failures.length > 0) {
            failed++;
            console.log(`FAIL ${scenario.machine}`);
            failures.forEach((f) => console.log(`    ${f}`));
        }
    }

    console.log(`scenario-replay: ${replayed} replayed, ${skipped.length} skipped, ${failed} failed`);
    skipped.forEach((s) => console.log(`    skipped ${s}`));
    carried.forEach((c) => console.log(`    carried ${c}`));
    if (failed > 0) {
        process.exit(1);
    }
    if (files.length === 0) {
        console.log('scenario-replay: no scenario was given; an empty comparison is not a clean one');
        process.exit(1);
    }
    // The floor is for the whole corpus; a run narrowed to some files is a hunt.
    if (process.argv.length <= 2 && replayed < MIN_REPLAYED) {
        console.log(`scenario-replay: only ${replayed} replayed, below the floor of ${MIN_REPLAYED}`);
        process.exit(1);
    }
}

const given = process.argv.slice(2);
const scenarios = given.length > 0
    ? given.map((f) => path.resolve(f))
    : fs.readdirSync(path.join(FIXTURES, 'scenarios'))
        .filter((f) => f.endsWith('.json'))
        .sort()
        .map((f) => path.join(FIXTURES, 'scenarios', f));
main(scenarios).catch((e) => {
    console.error(e);
    process.exit(1);
});
