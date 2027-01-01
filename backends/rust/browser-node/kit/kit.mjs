// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The kit a browser node is held to (docs/adr/0117, D2): its cases, run by a host against the
// binding's own server (`sce-rust-mesh`'s example `https_echo`, which answers every envelope a
// client sends with the same envelope) at the page's origin. Node runs it (`run_node.mjs`), and
// so do headless Chrome and Firefox (`run_browser.mjs`, `page.html`), each on its own parts:
// Node on its fetch, WebCrypto and timers with a store and a lock in memory, a browser on
// IndexedDB and Web Locks too.
//
// `env` is what a host gives the kit:
//   host       the name of the host and its version, which the report carries
//   Client     the module's class
//   platform() the platform a page of the origin is made of (`pagePlatform` in a browser)
//   origin     the origin that serves the page and the binding
//   server     what the server printed when it started: { key_id, public_key, fresh_ms }
//   chain      what the server of the chain printed when it started, as `server`: the server of
//              the machine `kit` (`kit/machine`, docs/adr/0117, D11), whose open machine
//              `viewer` the origin passes to it
//   kitMachine the module's constructor of the machine a page of the chain hosts (`kit_page`)
//   surface    the page's surface of `kit_page`, the module `sce-codegen surface` writes
//   control    { proxy(open) }: let the page's exchanges reach the server, or fail them at the
//              transport, as a network that is gone does
//              { answer(status) }: answer every exchange with `status` and pass none on, as a
//              server that refuses them does, or, with null, pass them on again
//              { end(member) }: end the incarnation the member (`<machine>/<id>`) of the open
//              machine the server binds stands under, as a lease that runs out ends it
//              { provider({ nonce, code_challenge, person, ago_ms }) }: the code the identity
//              provider of the chain's server gives for an address, answered by `person`, whom it
//              asked `ago_ms` ago; { provider({ reached: 0 | 1 }) }: whether that server reaches it
//              { loseProof() }: the server takes the next proof and its answer is lost
//              { spoil({ after, how }) }: the next download of a blob is "cut" after so many bytes of
//              its answer, or has the next one "change"d
//
// Each case answers nothing or throws why; `runKit` answers one row per case.

import { startNode, NodeRefused, steps, takeRedirect, toBase64 } from "../js/node.mjs";

const WAIT_MS = 20_000;
const SERVER = "kit";

/** The open machine whose instances the server binds (`https_echo`, docs/adr/0113). */
const OPEN = "phone";

/** The open machine of the chain (D11), whose instances host `kit_page` and its server binds. */
const VIEWER = "viewer";

/** The value of `kit` a page of the chain subscribes to, and its record (`kit/machine`). */
const BOARD = "board";
const BOARD_RECORD = '{"record":[["looked",false,{"uint":32},null]]}';

let names = 0;

/** A machine name no other case of this run posts under, so each starts with no pin. */
function unique(env) {
  names += 1;
  return `kit-${Date.now().toString(36)}-${Math.floor(Math.random() * 0x10000).toString(36)}-${names}`;
}

/** The name of a node's store, as the shell names it: of an instance, by its id too. */
function storeName(own, instance) {
  return instance === undefined ? `sce-node/${SERVER}/${own}` : `sce-node/${SERVER}/${own}/${instance}`;
}

/**
 * A lock manager that grants every request at once: the lock as it is to a page that took it
 * while its holder went on, not having noticed (docs/adr/0117, D5). Every page of it speaks.
 */
function everyoneLeads() {
  return {
    request(name, options, callback) {
      return Promise.resolve().then(() => callback({ name, mode: "exclusive" }));
    },
  };
}

/** An envelope the server sends back as it came: one CBOR byte string, told apart by `tag`. */
function envelopeOf(tag) {
  return Uint8Array.from([0x43, 0x6b, 0x69, tag & 0xff]);
}

/**
 * An envelope of `phone` of the event `note`, the smallest map the Mesh codec reads (its six
 * required entries, in the order of their keys), whose id ends in `tag`: a request of an
 * instance, which its store numbers when it accepts it.
 */
function noteOf(tag) {
  const id = new Uint8Array(16);
  id[15] = tag & 0xff;
  const text = (words) => [0x60 + words.length, ...[...words].map((letter) => letter.charCodeAt(0))];
  // pattern 1, fireForget; datacontenttype 0, none; data empty.
  const tail = [0x03, 0x01, 0x04, 0x00, 0x05, 0x40];
  return Uint8Array.from([0xa6, 0x00, 0x50, ...id, 0x01, ...text("phone"), 0x02, ...text("note"), ...tail]);
}

/**
 * `noteOf(tag)` with a deadline a millisecond after the Unix epoch, which has passed: its
 * `deadline_unix_ms`, key 12, the last entry of its map of seven.
 */
function overdue(tag) {
  const note = noteOf(tag);
  return Uint8Array.from([0xa7, ...note.subarray(1), 0x0c, 0x01]);
}

/** The id of an envelope of `noteOf`: the first entry of its map, numbered or not. */
function idOf(bytes) {
  return bytes.subarray(3, 19);
}

/**
 * The number the store gave an envelope of `noteOf` (a number below 24): its `sequence_no`, key
 * 14, the last entry of its map of seven; null where it carries none.
 */
function sequenceOf(bytes) {
  return bytes[0] === 0xa7 && bytes[bytes.length - 2] === 0x0e ? bytes[bytes.length - 1] : null;
}

function same(a, b) {
  return a.length === b.length && a.every((byte, at) => byte === b[at]);
}

function check(holds, what) {
  if (!holds) throw new Error(what);
}

function settingsOf(env, own, changes = {}) {
  return {
    base: env.origin,
    own,
    server: SERVER,
    hold_ms: 1000,
    exchange_timeout_ms: 5000,
    backoff: { initial_ms: 100, max_ms: 500, factor: 2, jitter: true },
    verify: [{ id: env.server.key_id, public_key: env.server.public_key }],
    ...changes,
  };
}

/** What a node published, and a wait for the first event from `from` on that passes `test`. */
function recorder() {
  const events = [];
  const waiters = new Set();
  const onEvent = (event) => {
    events.push(event);
    for (const waiter of [...waiters]) {
      if (events.length - 1 >= waiter.from && waiter.test(event)) {
        waiters.delete(waiter);
        waiter.resolve(event);
      }
    }
  };
  const until = (test, what, from = 0, ms = WAIT_MS) => {
    const seen = events.slice(from).find(test);
    if (seen) return Promise.resolve(seen);
    return new Promise((resolve, reject) => {
      const waiter = { test, resolve, from };
      waiters.add(waiter);
      setTimeout(() => {
        if (waiters.delete(waiter)) reject(new Error(`no ${what} within ${ms} ms`));
      }, ms);
    });
  };
  return { events, onEvent, until, mark: () => events.length };
}

const is = (tell) => (event) => event.tell === tell;
const arrivedAs = (envelope) => (event) => event.tell === "arrived" && same(event.envelope, envelope);
const arrivedWithId = (envelope) => (event) => event.tell === "arrived" && same(idOf(event.envelope), idOf(envelope));

/**
 * A node of `own`, whose page keeps what arrives and reports it held, as a page that keeps what
 * its node hands it does: the server then deletes it from the mailbox (ADR 0109, D10).
 */
async function start(env, own, changes = {}, platform = env.platform()) {
  const seen = recorder();
  let node = null;
  node = await startNode({
    settings: settingsOf(env, own, changes),
    platform,
    Client: env.Client,
    onEvent: (event) => {
      seen.onEvent(event);
      if (event.tell === "arrived") node?.held(event.mark);
    },
  });
  return { node, seen };
}

/** A node that speaks and whose server took it: it holds the lock, and a request of it was taken. */
async function speaking(env, own, changes = {}, platform = env.platform()) {
  const started = await start(env, own, changes, platform);
  await started.seen.until(is("leading"), "lock");
  await started.seen.until(is("ready"), "ready server");
  return started;
}

async function outboxOf(env, own, instance) {
  const store = await env.platform().openStore(storeName(own, instance));
  try {
    return await store.outbox();
  } finally {
    store.close();
  }
}

/** What the store of the instance `instance` of the open machine holds of its membership. */
async function membershipOf(env, instance) {
  const store = await env.platform().openStore(storeName(OPEN, instance));
  try {
    return await store.membership();
  } finally {
    store.close();
  }
}

// ── Blobs (docs/adr/0153, D6) ───────────────────────────────────────────────────────────────────

/** A file of `size` bytes, none like the one before it, and the bytes. */
function fileOf(size) {
  const bytes = Uint8Array.from({ length: size }, (_, at) => (at * 31 + (at >> 8)) & 0xff);
  return { file: new File([bytes], "photo.png", { type: "image/png" }), bytes };
}

async function digestOf(env, bytes) {
  const digest = await env.platform().crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** What a transfer threw, or null. */
async function thrownBy(asked) {
  try {
    await asked();
    return null;
  } catch (error) {
    return error;
  }
}

// ── A person behind an instance of the chain (docs/adr/0117, the amendment of 2026-12-27) ───────

/** How long the server of the chain has an offer wait, and a person stand (`kit/machine`). */
const OFFER_MS = 60_000;
const PERSON_MS = 120_000;

/** The platform of a page whose clock is `ahead()` ms ahead of the host's. */
function aheadBy(env, ahead) {
  const platform = env.platform();
  return { ...platform, now: () => platform.now() + ahead() };
}

/**
 * A machine that rests, and answers each event with `count` envelopes of one step, which
 * `kit_page` never sends.
 */
function sending(count) {
  const variables = { answered: 0, failed: 0, seen: 0 };
  const snapshot = JSON.stringify({ configuration: ["idle"], variables, truncated: false });
  const sent = Array.from({ length: count }, (_, at) => ({ send: toBase64(noteOf(20 + at)) }));
  return () => ({
    woken: () => JSON.stringify([{ snapshot }]),
    raise: () => JSON.stringify(sent),
    told: () => "[]",
    free: () => {},
  });
}

/** What a page raised, or asked, was refused for: the code, or what it threw, or null. */
async function refusalOf(asked) {
  try {
    await asked();
    return null;
  } catch (error) {
    return error instanceof NodeRefused ? error.code : String(error);
  }
}

/** A page of the instance `instance` of the chain, which acts for people, with its surface. */
async function pageOf(env, instance, { redirect = null, platform = env.platform(), person = "required" } = {}) {
  const seen = recorder();
  const node = await startNode({
    settings: settingsOf(env, VIEWER, {
      instance,
      person,
      verify: [{ id: env.chain.key_id, public_key: env.chain.public_key }],
      subscribed: [{ value: BOARD, record: BOARD_RECORD }],
    }),
    platform,
    Client: env.Client,
    onEvent: seen.onEvent,
    machine: env.kitMachine,
    redirect,
  });
  const surface = env.surface.bind(node.port());
  const [snapshots, values] = [recorder(), recorder()];
  surface.subscribe(snapshots.onEvent);
  surface.subscribeValue(BOARD, values.onEvent);
  return { node, seen, surface, snapshots, values };
}

/** The parameters of the address `signIn` answers on the page `page`. */
async function addressOf({ node }) {
  const { address } = await node.signIn();
  check(typeof address === "string", "signIn answered no address");
  return new URL(address);
}

/**
 * What a page takes of the address the person comes back to, whom their provider asked at
 * `address`: the code it gives for `person`, or `answer` in its place.
 */
async function comeBack(env, address, { person = "ann", ago_ms = 0, answer = null } = {}) {
  const { nonce, state, code_challenge } = Object.fromEntries(address.searchParams);
  const given = answer ?? (await env.control.provider({ nonce, code_challenge, person, ago_ms }));
  const query = new URLSearchParams({ ...given, state, error_description: "words of anybody" });
  const replaced = [];
  const redirect = takeRedirect({
    location: { search: `?${query}`, pathname: "/home", hash: "#list" },
    history: { state: { at: 1 }, replaceState: (...entry) => replaced.push(entry) },
  });
  check(
    JSON.stringify(replaced) === JSON.stringify([[{ at: 1 }, "", "/home#list"]]),
    `the address was left as ${JSON.stringify(replaced)}`,
  );
  check(!JSON.stringify(redirect).includes("words"), "the page took words of whoever made the address");
  return redirect;
}

/** `person` signs in on the instance `instance`: the page they come back into, as they stand. */
async function signedIn(env, instance, { person = "ann", from = null, ...options } = {}) {
  const asking = from ?? (await pageOf(env, instance, options));
  const redirect = await comeBack(env, await addressOf(asking), { person });
  if (from === null) await asking.node.close();
  const page = await pageOf(env, instance, { ...options, redirect });
  const event = await page.seen.until(is("signed_in"), `${person} signed in`);
  await page.snapshots.until((snapshot) => snapshot?.configuration.includes("idle"), "machine of the person");
  return { ...page, event };
}

/** Whether the snapshots `told` end with one of `failed` requests undone and then with nothing. */
function endsWith(told, failed) {
  const [last, none] = told.slice(-2);
  return none === null && last !== null && last !== undefined && last.variables.failed === failed;
}

/** Wait until the store of the page's node holds `count` envelopes its server does not. */
async function untilUncarried({ node }, count) {
  const late = Date.now() + WAIT_MS;
  while ((await node.uncarried()) !== count) {
    if (Date.now() > late) throw new Error(`the store does not hold ${count} envelopes`);
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
}

const CASES = [
  {
    // D2, D4, D6: the first request is refused for its freshness and signed again with the value
    // the refusal gives, every answer is verified under the server's key, what the page accepted
    // reaches the server and comes back, and the store releases it once the server holds it.
    name: "a node speaks to its server and hears it",
    async run(env) {
      const own = unique(env);
      const { node, seen } = await speaking(env, own);
      try {
        const persisted = await seen.until(is("persisted"), "published persistence");
        const manager = env.platform().storage !== undefined;
        check(
          manager ? typeof persisted.value === "boolean" : persisted.value === null,
          `the persistence published is ${persisted.value}`,
        );
        const envelope = envelopeOf(1);
        const number = await node.accept(envelope);
        check(Number.isInteger(number) && number > 0, `the store numbered the envelope ${number}`);
        const arrived = await seen.until(arrivedAs(envelope), "echo of what the page accepted");
        check(arrived.mark && arrived.mark.number >= 1, "an arrival carries no mark to report");
        await seen.until((event) => event.tell === "carried" && event.count === 1, "release");
        check((await outboxOf(env, own)).length === 0, "the store still holds what its server holds");
      } finally {
        await node.close();
      }
    },
  },
  {
    // D3: the key is the platform's, not extractable, kept by the store, and the same key speaks
    // for the node when the page starts again, which the server, pinned to it, takes.
    name: "the key cannot leave and is the one the node keeps",
    async run(env) {
      const own = unique(env);
      const first = await speaking(env, own);
      const keyId = first.node.keyId();
      await first.node.close();
      const platform = env.platform();
      const store = await platform.openStore(storeName(own));
      const pair = await store.key();
      store.close();
      check(pair !== undefined, "the store keeps no key");
      check(pair.privateKey.extractable === false, "the private key is extractable");
      check(pair.privateKey.algorithm.name === "Ed25519", "the key is not Ed25519");
      let exported = false;
      try {
        await platform.crypto.subtle.exportKey("pkcs8", pair.privateKey);
        exported = true;
      } catch {
        // What the platform answers a key that cannot leave.
      }
      check(!exported, "the private key was exported");
      const second = await speaking(env, own);
      try {
        check(second.node.keyId() === keyId, "the node speaks with another key after a restart");
      } finally {
        await second.node.close();
      }
    },
  },
  {
    // D6: what the page accepted is in the store before it is told so, stays there while its
    // server cannot be reached and after the page ends, and the page that speaks next carries it.
    name: "what was accepted is kept until its server holds it",
    async run(env) {
      const own = unique(env);
      const first = await speaking(env, own);
      const envelope = envelopeOf(3);
      try {
        await env.control.proxy(false);
        await first.node.accept(envelope);
        await first.seen.until(is("interrupted"), "interruption");
      } finally {
        await first.node.close();
        await env.control.proxy(true);
      }
      const kept = await outboxOf(env, own);
      check(kept.length === 1 && same(kept[0].bytes, envelope), "the store lost what was accepted");
      const next = await speaking(env, own);
      try {
        await next.seen.until(arrivedAs(envelope), "echo of what the page before accepted");
        await next.seen.until((event) => event.tell === "carried" && event.count === 1, "release");
        check((await outboxOf(env, own)).length === 0, "the store still holds what its server holds");
      } finally {
        await next.node.close();
      }
    },
  },
  {
    // D5: of two pages of the origin, the one that holds the lock speaks; the other hands it what
    // it accepts through the store and hears what it publishes; when the first ends, the second
    // takes the lock and speaks.
    name: "one page speaks for the origin",
    async run(env) {
      const own = unique(env);
      const first = await speaking(env, own);
      let second = null;
      try {
        second = await start(env, own);
        check(!second.node.leading, "a second page speaks while the first holds the lock");
        const envelope = envelopeOf(4);
        await second.node.accept(envelope);
        await second.seen.until(arrivedAs(envelope), "echo heard by the page that does not speak");
        await first.seen.until(arrivedAs(envelope), "echo at the page that speaks");
        check(!second.seen.events.some(is("leading")), "the second page spoke");
        const before = second.seen.mark();
        await first.node.close();
        await second.seen.until(is("leading"), "lock taken from the page that ended", before);
        await second.seen.until(is("ready"), "ready server of the page that took the lock", before);
        const after = envelopeOf(5);
        await second.node.accept(after);
        await second.seen.until(arrivedAs(after), "echo at the page that took the lock");
      } finally {
        await first.node.close();
        await second?.node.close();
      }
    },
  },
  {
    // ADR 0181, D13: an envelope its server refused for good, by a status asking again does not
    // change (here `404`), is a dead letter: the store lets it go, the node publishes the refusal
    // once, and no page carries it again.
    name: "what its server refused for good leaves the store",
    async run(env) {
      const own = unique(env);
      const first = await speaking(env, own);
      const envelope = envelopeOf(6);
      try {
        await env.control.answer(404);
        await first.node.accept(envelope);
        const refused = await first.seen.until(is("refused"), "refusal");
        check(
          refused.envelope !== undefined && same(refused.envelope, envelope) && refused.status === 404,
          `the refusal published is ${JSON.stringify(refused)}`,
        );
        check((await outboxOf(env, own)).length === 0, "the store still holds what its server refused");
      } finally {
        await env.control.answer(null);
        await first.node.close();
      }
      check(first.seen.events.filter(is("refused")).length === 1, "the refusal was published twice");
      const next = await speaking(env, own);
      try {
        const after = envelopeOf(7);
        await next.node.accept(after);
        await next.seen.until(arrivedAs(after), "echo of what was accepted after the refusal");
        check(!next.seen.events.some(arrivedAs(envelope)), "a page carried what its server refused");
      } finally {
        await next.node.close();
      }
    },
  },
  {
    // SCE_MESH.md section 22.4: a request whose deadline passed before its server took it in is
    // withdrawn: the store lets it go, the node publishes it once, and no page carries it.
    name: "a request past its deadline leaves the store",
    async run(env) {
      const own = unique(env);
      const first = await speaking(env, own);
      const late = overdue(8);
      try {
        await first.node.accept(late);
        const expired = await first.seen.until(is("expired"), "withdrawal");
        check(
          expired.envelope !== undefined && same(expired.envelope, late),
          `the withdrawal published is ${JSON.stringify(expired)}`,
        );
        check((await outboxOf(env, own)).length === 0, "the store still holds a request past its deadline");
        const after = envelopeOf(9);
        await first.node.accept(after);
        await first.seen.until(arrivedAs(after), "echo of what was accepted after the withdrawal");
      } finally {
        await first.node.close();
      }
      check(first.seen.events.filter(is("expired")).length === 1, "the withdrawal was published twice");
      check(!first.seen.events.some(arrivedAs(late)), "a request past its deadline was carried");
    },
  },
  {
    // D5 and D6, of the store alone, as the shell's store and the kit's in memory both keep them,
    // each change one transaction: the nonce of a join is the first one kept; an offer is kept
    // only for the join the store waits on and only where it holds no incarnation; an instance's
    // request is accepted only while the store holds an incarnation, numbered within it from one
    // (BrowserNode.tla's `PAccept` and `PTake`); a fence lets go of the incarnation only where
    // the store holds it, and deletes what was accepted under it.
    name: "the nonce of a join and the incarnation are the store's",
    async run(env) {
      const store = await env.platform().openStore(storeName(OPEN, unique(env)));
      try {
        const none = await store.membership();
        check(none.incarnation === null && none.nonce === null, "a new store holds a membership");
        const nonce = async (text) => (await store.change(steps.nonce(text))).kept;
        check((await nonce("n1")).nonce === "n1", "the first nonce was not kept");
        check((await nonce("n2")).nonce === "n1", "a second nonce took the first's place");
        // A stand-in for the module's numbering: the number, after the bytes.
        const numbering = (bytes, n) => Uint8Array.from([...bytes, n]);
        check(
          (await store.accept(envelopeOf(8), numbering)) === null,
          "a request was accepted under no incarnation",
        );
        check((await store.outbox()).length === 0, "the store kept a request it did not accept");
        const other = await store.change(steps.offer("5", "n2"));
        check(
          !other.answer && other.kept.incarnation === null && other.kept.nonce === "n1",
          "an offer to a join the store does not wait on was kept",
        );
        const taken = await store.change(steps.offer("5", "n1"));
        check(
          taken.answer && taken.kept.incarnation === "5" && taken.kept.nonce === null,
          `the offer to the join the store waits on was not kept: ${JSON.stringify(taken)}`,
        );
        check((await nonce("n3")).incarnation === "5", "a nonce was kept beside an incarnation");
        const again = await store.change(steps.offer("6", null));
        check(!again.answer && again.kept.incarnation === "5", "an offer took an incarnation's place");
        await store.accept(envelopeOf(9), numbering);
        await store.accept(envelopeOf(10), numbering);
        const accepted = await store.outbox();
        check(
          accepted.length === 2 &&
            accepted.every((entry, at) => entry.incarnation === "5" && entry.sequence === at + 1) &&
            accepted.every((entry, at) => entry.bytes[entry.bytes.length - 1] === at + 1),
          `what was accepted is not numbered within the incarnation: ${JSON.stringify(accepted)}`,
        );
        const stale = await store.change(steps.fenced("4"));
        check(
          stale.answer === null && stale.kept.incarnation === "5" && (await store.outbox()).length === 2,
          "the fence of another incarnation let go of the store's",
        );
        const fenced = await store.change(steps.fenced("5"));
        check(
          fenced.answer !== null && fenced.kept.incarnation === null && fenced.kept.nonce === null,
          "the fence of the store's incarnation did not let go of it",
        );
        check(
          fenced.dropped.length === 2 && (await store.outbox()).length === 0,
          "what was accepted under the incarnation a fence ended is still kept",
        );
        await nonce("n4");
        await store.change(steps.offer("6", "n4"));
        await store.accept(envelopeOf(11), numbering);
        const [first] = await store.outbox();
        check(
          first?.incarnation === "6" && first.sequence === 1,
          "the next incarnation's requests are not numbered from one",
        );
        const plain = await store.accept(envelopeOf(12));
        const kept = (await store.outbox()).find((entry) => entry.number === plain);
        check(
          kept?.sequence === null && kept.bytes.length === 4,
          "the request of a node that is no instance was numbered",
        );
      } finally {
        store.close();
      }
    },
  },
  {
    // ADR 0152 D7 and D6, of the store alone: what the core holds of its subscriptions is kept
    // with what was presented of the values, in one transaction, under the incarnation the store
    // holds; nothing of it is kept while it holds none, as nothing is accepted; and a fence of
    // that incarnation deletes it, answering the values it presented.
    name: "what is held of the values is kept under the incarnation",
    async run(env) {
      const store = await env.platform().openStore(storeName(OPEN, unique(env)));
      try {
        check((await store.restored()).values === null, "a new store holds values");
        await store.change(steps.nonce("n1"));
        await store.keepValues("h0", [["board", { id: 0 }]]);
        check((await store.restored()).values === null, "values were kept under no incarnation");
        await store.change(steps.offer("5", "n1"));
        await store.keepValues("h1", [["board", { id: 1 }]]);
        const taken = await store.restored();
        check(
          taken.membership.incarnation === "5" && taken.values?.incarnation === "5" && taken.values.held === "h1",
          `what is held is not kept under the incarnation: ${JSON.stringify(taken)}`,
        );
        await store.keepValues("h2", [
          ["board", { id: 2 }],
          ["chat", { id: 3 }],
        ]);
        await store.keepValues("h3", [["chat", null]]);
        const { values } = await store.restored();
        check(
          values.held === "h3" && JSON.stringify(values.presented) === JSON.stringify({ board: { id: 2 } }),
          `the store does not present what was kept last: ${JSON.stringify(values)}`,
        );
        const stale = await store.change(steps.fenced("4"));
        check(
          stale.answer === null && (await store.restored()).values !== null,
          "the fence of another incarnation deleted the values",
        );
        const fenced = await store.change(steps.fenced("5"));
        check(
          fenced.answer !== null && fenced.values.length === 1 && fenced.values[0] === "board",
          `the fence did not answer the values it deleted: ${JSON.stringify(fenced.values)}`,
        );
        check((await store.restored()).values === null, "the store kept the values of the incarnation a fence ended");
      } finally {
        store.close();
      }
    },
  },
  {
    // D5, BrowserNode.tla's `PNonce` and `PJoin`: two pages that both believe they hold the lock
    // both speak and both join, with the one nonce the store kept first, so the server offers
    // them one incarnation, which the store takes once, and neither fences the other: they lose
    // nothing but time. The store numbers the request the first of that incarnation.
    name: "two pages that both speak join as one instance",
    async run(env) {
      const instance = unique(env);
      const platform = { ...env.platform(), locks: everyoneLeads() };
      const started = await Promise.allSettled([
        start(env, OPEN, { instance }, platform),
        start(env, OPEN, { instance }, platform),
      ]);
      const pages = started.filter(({ status }) => status === "fulfilled").map(({ value }) => value);
      try {
        check(pages.length === 2, `a page did not start: ${started.map(({ reason }) => reason)}`);
        for (const { seen } of pages) {
          await seen.until(is("leading"), "lock");
          await seen.until(is("ready"), "ready server");
        }
        await Promise.any(pages.map(({ seen }) => seen.until(is("joined"), "incarnation the store took")));
        const kept = await membershipOf(env, instance);
        check(kept.incarnation !== null, "the store holds no incarnation");
        const joined = pages.flatMap(({ seen }) => seen.events.filter(is("joined")));
        check(
          joined.length === 1 && joined[0].incarnation === kept.incarnation,
          `the store took other incarnations than one: ${JSON.stringify(joined)}`,
        );
        // Both pages poll the one mailbox, and either may be the one the echo reaches.
        const envelope = noteOf(10);
        await pages[1].node.accept(envelope);
        const echo = await Promise.any(pages.map(({ seen }) => seen.until(arrivedWithId(envelope), "echo")));
        check(sequenceOf(echo.envelope) === 1, "the request was not numbered first of the incarnation");
        check(
          !pages.some(({ seen }) => seen.events.some(is("fenced"))),
          "a page was fenced: the two joins were offered two incarnations",
        );
      } finally {
        for (const { node } of pages) await node.close();
      }
    },
  },
  {
    // D5, BrowserNode.tla's `PAccept`: an instance's store accepts nothing while it holds no
    // incarnation, so a request handed before the node is joined is refused and nothing of it is
    // kept; the page hands it again once the node publishes `joined`, and the store numbers it
    // the first of the incarnation.
    name: "an instance accepts nothing before it is joined",
    async run(env) {
      const instance = unique(env);
      await env.control.proxy(false);
      let started = null;
      try {
        started = await start(env, OPEN, { instance });
        await started.seen.until(is("leading"), "lock");
        const envelope = noteOf(13);
        let refused = null;
        try {
          await started.node.accept(envelope);
        } catch (error) {
          refused = error;
        }
        check(
          refused instanceof NodeRefused && refused.code === "unjoined",
          `a request was accepted before the node was joined: ${refused}`,
        );
        check((await outboxOf(env, OPEN, instance)).length === 0, "the store kept a request it refused");
        const upload = await refusalOf(() => started.node.upload(new Blob(["x"])));
        check(upload === "unjoined", `a blob was uploaded before the node was joined: ${upload}`);
        await env.control.proxy(true);
        await started.seen.until(is("joined"), "incarnation the store took");
        await started.node.accept(envelope);
        const echo = await started.seen.until(arrivedWithId(envelope), "echo of the request handed again");
        check(sequenceOf(echo.envelope) === 1, "the request handed again was not numbered first");
      } finally {
        await env.control.proxy(true);
        await started?.node.close();
      }
    },
  },
  {
    // D5 and D6, BrowserNode.tla's `PFenced`: a fence of the incarnation the store holds lets go
    // of it and of what was accepted under it in one transaction; the node publishes those as of
    // unknown outcome, joins anew, and is taken under another incarnation, which the store holds
    // and whose requests it numbers from one again (`PTake`).
    name: "a fence lets go of the incarnation and what was accepted under it",
    async run(env) {
      const instance = unique(env);
      const { node, seen } = await speaking(env, OPEN, { instance });
      const envelope = noteOf(11);
      try {
        await seen.until(is("joined"), "incarnation the store took");
        const before = await membershipOf(env, instance);
        check(before.incarnation !== null, "the store holds no incarnation of the node that speaks");
        await env.control.proxy(false);
        await node.accept(envelope);
        await seen.until(is("interrupted"), "interruption");
        const ended = await env.control.end(`${OPEN}/${instance}`);
        check(ended.incarnations === 1, `the server ended ${JSON.stringify(ended)}`);
        const mark = seen.mark();
        await env.control.proxy(true);
        const fenced = await seen.until(is("fenced"), "fence", mark);
        check(
          fenced.envelopes.length === 1 &&
            same(idOf(fenced.envelopes[0]), idOf(envelope)) &&
            sequenceOf(fenced.envelopes[0]) === 1,
          "the fence did not tell what was accepted under the incarnation",
        );
        await seen.until(is("joined"), "incarnation the store took after the fence", mark);
        const after = await membershipOf(env, instance);
        check(
          after.incarnation !== null && after.incarnation !== before.incarnation,
          `the store holds ${after.incarnation} after a fence of ${before.incarnation}`,
        );
        check((await outboxOf(env, OPEN, instance)).length === 0, "the store kept what the fence ended");
        check(!seen.events.some(arrivedWithId(envelope)), "what the fence ended was carried");
        const next = noteOf(12);
        await node.accept(next);
        const echo = await seen.until(arrivedWithId(next), "echo under the next incarnation", mark);
        check(sequenceOf(echo.envelope) === 1, "the next incarnation's request was not numbered from one");
      } finally {
        await env.control.proxy(true);
        await node.close();
      }
    },
  },
  {
    // docs/adr/0153, D6: the page that speaks and one that does not each send a file as the browser
    // does, which writes its length, and are granted the one reference the blob has for this node; its
    // bytes come back the same; and a hold that was ended is no longer there, by the server's word. Red
    // if the module signs another length than the browser sends, or only one page has the node's key.
    name: "a file goes up and comes back in any page of the node",
    async run(env) {
      const instance = unique(env);
      const first = await speaking(env, OPEN, { instance });
      const second = await start(env, OPEN, { instance });
      try {
        await first.seen.until(is("joined"), "incarnation the store took");
        const { file, bytes } = fileOf(300_000);
        const sha256 = await digestOf(env, bytes);
        const granted = [];
        for (const { node } of [first, second]) {
          const reference = await node.upload(file);
          check(
            /^blob:[0-9a-f]{32}$/.test(reference.handle) &&
              reference.size === "300000" &&
              reference.sha256 === sha256,
            `the file was granted as ${JSON.stringify(reference)}`,
          );
          granted.push(reference);
          const blob = await node.download({ ...reference, media_type: "image/png" }).fetch();
          check(same(new Uint8Array(await blob.arrayBuffer()), bytes), "the bytes came back as others");
        }
        check(granted[0].handle === granted[1].handle, "one node was granted one blob by two handles");
        const empty = await first.node.upload(new Blob([]));
        check(empty.size === "0", `a file of nothing was granted as ${JSON.stringify(empty)}`);
        const nothing = await first.node.download(empty).fetch();
        check(nothing.size === 0, "a file of nothing came back with bytes");

        await second.node.release(granted[0].handle);
        const gone = await thrownBy(() => first.node.download(granted[0]).fetch());
        check(
          gone?.code === "refused" && gone.status === 404 && gone.proved === true,
          `a hold that was ended answers ${gone} (${gone?.status})`,
        );
      } finally {
        await second.node.close();
        await first.node.close();
      }
    },
  },
  {
    // docs/adr/0153, D5 and D6: a download that broke off says so and goes on where it stands; one with
    // a byte changed on its way is never shown, and stays refused; and a page stops a transfer by its
    // own signal, or by closing the node. Red if a part of a blob is given for the whole.
    name: "a download that broke off goes on, and one that changed is refused",
    async run(env) {
      const instance = unique(env);
      const { node, seen } = await speaking(env, OPEN, { instance });
      try {
        await seen.until(is("joined"), "incarnation the store took");
        const { file, bytes } = fileOf(300_000);
        const reference = await node.upload(file);

        await env.control.spoil({ after: 100_000, how: "cut" });
        const download = node.download(reference);
        const cut = await thrownBy(() => download.fetch());
        check(cut?.code === "cut", `a download that broke off was told as ${cut}`);
        check(download.at > 0 && download.at <= 100_000, `it stands at ${download.at}`);
        const blob = await download.fetch();
        check(same(new Uint8Array(await blob.arrayBuffer()), bytes), "it went on with other bytes");

        await env.control.spoil({ after: 100_000, how: "change" });
        const changed = node.download(reference);
        for (const when of ["as it came", "asked again"]) {
          const refused = await thrownBy(() => changed.fetch());
          check(refused?.code === "changed", `${when}, other bytes were told as ${refused}`);
        }

        const word = new Error("the person changed their mind");
        const stopped = await thrownBy(() => node.upload(file, { signal: AbortSignal.abort(word) }));
        check(stopped === word, `a stopped upload threw ${stopped}`);
      } finally {
        await node.close();
      }
      const closed = await thrownBy(() => node.upload(new Blob(["x"])));
      check(closed?.code === "closed", `a closed node took an upload: ${closed}`);
    },
  },
  {
    // SCE_MESH.md section 22.9 and D4: an answer the server's key did not sign, a refusal for freshness among
    // them, is taken nothing of, and the node is never ready.
    name: "an answer the trusted key did not sign is not taken",
    async run(env) {
      const own = unique(env);
      const stranger = "A".repeat(42) + "E";
      const { node, seen } = await start(env, own, {
        verify: [{ id: env.server.key_id, public_key: stranger }],
      });
      try {
        await seen.until(is("unauthenticated"), "refusal of an answer by another key");
        check(!seen.events.some(is("ready")), "a server whose answers do not verify was ready");
      } finally {
        await node.close();
      }
    },
  },
  {
    // D9: the binding is to the origin that served the page.
    name: "a server of another origin is refused",
    async run(env) {
      let refused = null;
      try {
        const { node } = await start(env, unique(env), { base: "http://127.0.0.1:1" });
        await node.close();
      } catch (error) {
        refused = error;
      }
      check(refused instanceof NodeRefused && refused.code === "settings", `refused as ${refused}`);
      check(/origin/.test(refused.message), `refused for another reason: ${refused.message}`);
    },
  },
  {
    // D3: a platform whose Web Cryptography API makes no Ed25519 key is refused by name, and no
    // key of another kind is made in its place.
    name: "a platform without Ed25519 is refused by name",
    async run(env) {
      const platform = env.platform();
      const subtle = platform.crypto.subtle;
      const without = {
        ...platform,
        crypto: {
          getRandomValues: (bytes) => platform.crypto.getRandomValues(bytes),
          subtle: {
            generateKey: () =>
              Promise.reject(new DOMException("Unrecognized name.", "NotSupportedError")),
            exportKey: (...args) => subtle.exportKey(...args),
            sign: (...args) => subtle.sign(...args),
          },
        },
      };
      const own = unique(env);
      let refused = null;
      try {
        const { node } = await start(env, own, {}, without);
        await node.close();
      } catch (error) {
        refused = error;
      }
      check(refused instanceof NodeRefused && refused.code === "ed25519", `refused as ${refused}`);
      const store = await platform.openStore(storeName(own));
      const pair = await store.key();
      store.close();
      check(pair === undefined, "a key was kept in place of the Ed25519 one");
    },
  },
  {
    // D11, the whole chain: a page raises an event through the surface its document generates,
    // the surface hands it to the port the node serves, the machine the node hosts sends its
    // request through the node, and the server's answer, and the value it publishes, come back
    // the same way. Then the incarnation ends while the node cannot reach its server: the node is
    // fenced (412) when it reaches it again and joins anew, and under the new incarnation a
    // request is answered and the value moves again, with no request of the page lost or ended.
    name: "a page reaches its machine through its surface, the node's port and the node",
    async run(env) {
      const instance = unique(env);
      const seen = recorder();
      const node = await startNode({
        settings: settingsOf(env, VIEWER, {
          instance,
          verify: [{ id: env.chain.key_id, public_key: env.chain.public_key }],
          subscribed: [{ value: BOARD, record: BOARD_RECORD }],
        }),
        platform: env.platform(),
        Client: env.Client,
        onEvent: seen.onEvent,
        machine: env.kitMachine,
      });
      const page = env.surface.bind(node.port());
      const snapshots = recorder();
      const values = recorder();
      const stopSnapshots = page.subscribe(snapshots.onEvent);
      const stopValues = page.subscribeValue(BOARD, values.onEvent);
      const holding = (variables) => (snapshot) =>
        Object.entries(variables).every(([name, value]) => snapshot.variables[name] === value);
      const resting = (snapshot) => snapshot.configuration.includes("idle");
      try {
        const first = await seen.until(is("joined"), "incarnation the store took");
        await snapshots.until(resting, "machine at rest");
        await page.raise({ name: "look" });
        await snapshots.until(holding({ answered: 1, failed: 0 }), "answer to the first request");
        await values.until((value) => value.looked === 1, "value the first request moved");
        await snapshots.until(holding({ seen: 1 }), "value told to the machine");

        await env.control.proxy(false);
        await seen.until(is("interrupted"), "interruption");
        const ended = await env.control.end(`${VIEWER}/${instance}`);
        check(ended.incarnations === 1, `the server ended ${JSON.stringify(ended)}`);
        const mark = seen.mark();
        await env.control.proxy(true);
        await seen.until(is("fenced"), "fence", mark);
        const joined = await seen.until(is("joined"), "incarnation after the fence", mark);
        check(joined.incarnation !== first.incarnation, "the node joined under the incarnation that ended");

        await page.raise({ name: "look" });
        await snapshots.until(holding({ answered: 2, failed: 0 }), "answer under the new incarnation");
        await values.until((value) => value.looked === 2, "value under the new incarnation");
        await snapshots.until(holding({ seen: 2 }), "value told under the new incarnation");
      } finally {
        stopSnapshots();
        stopValues();
        await env.control.proxy(true);
        await node.close();
      }
    },
  },
  {
    // Points 1 to 5, 7 and 9: a page nobody signed in at makes no exchange and says so; each page
    // of the origin is given the one address; the page that asked may be gone when the person
    // returns into another; the machine is theirs, and nothing was shown before; a page opened later
    // is told who stands and shown the same; the same return again is stale, to that page alone; and
    // a sign-out in any page ends what each shows, last snapshot first, and says where the provider
    // signs them out. The next sign-in asks for a new authentication, and a provider that gives an
    // older one is told by name.
    name: "a person signs in through any page and signs out of every one",
    async run(env) {
      const instance = unique(env);
      const pages = [];
      const open = async (options) => {
        const page = await pageOf(env, instance, options);
        pages.push(page);
        return page;
      };
      try {
        const first = await open();
        await first.seen.until(is("person_needed"), "the word that a person is needed");
        const before = await refusalOf(() => first.surface.raise({ name: "look" }));
        check(before === "unjoined", `an event was raised before anybody stood: ${before}`);
        const unsent = await refusalOf(() => first.node.accept(noteOf(1)));
        check(unsent === "unjoined", `an envelope was accepted before anybody stood: ${unsent}`);
        const upload = await refusalOf(() => first.node.upload(new Blob(["x"])));
        check(upload === "unjoined", `a blob was uploaded before anybody stood: ${upload}`);
        const address = await addressOf(first);
        const parameters = Object.fromEntries(address.searchParams);
        check(
          address.origin === "https://id.example" && parameters.tenant === "kit" && parameters.client_id === "kit",
          `the address is not the provider's: ${address}`,
        );
        check(
          ["nonce", "state", "code_challenge"].every((name) => /^[A-Za-z0-9_-]{43}$/.test(parameters[name])) &&
            parameters.code_challenge_method === "S256" &&
            parameters.prompt === undefined,
          `the address does not carry the trip: ${address}`,
        );
        const second = await open();
        await second.seen.until(is("person_needed"), "the same word on a page opened later");
        check((await addressOf(second)).href === address.href, "a second page was given another address");
        await first.node.close();

        const redirect = await comeBack(env, address);
        const third = await open({ redirect });
        for (const page of [second, third]) {
          const event = await page.seen.until(is("signed_in"), "the word that the person stands");
          check(event.for_ms > 0 && event.for_ms <= PERSON_MS, `they stand for ${event.for_ms} ms`);
          await page.snapshots.until((snapshot) => snapshot?.configuration.includes("idle"), "machine at rest");
          check(!page.snapshots.events.includes(null), "a page was told that nothing is shown");
        }
        await third.surface.raise({ name: "look" });
        await third.snapshots.until((snapshot) => snapshot?.variables.answered === 1, "answer to the person");
        const looked = await third.values.until((value) => value !== null, "value the person subscribes to");

        const fourth = await open();
        await fourth.seen.until(is("signed_in"), "the same word on a page opened later");
        await fourth.snapshots.until((snapshot) => snapshot?.variables.answered === 1, "the same snapshot");
        await fourth.values.until((value) => value?.looked >= looked.looked, "the same value");
        await untilUncarried(fourth, 0);

        const mark = second.seen.mark();
        const again = await open({ redirect });
        await again.seen.until(is("stale"), "the word that the return is of no trip");
        check(!second.seen.events.slice(mark).some(is("stale")), "another page was told of the stale return");

        const logout = await fourth.node.signOut();
        check(logout === "https://id.example/end?client_id=kit", `the provider signs them out at ${logout}`);
        for (const page of [second, third, fourth]) {
          await page.seen.until(is("signed_out"), "the word that they signed out");
          check(endsWith(page.snapshots.events, 0), "the last snapshot was not told before nothing was shown");
          check(page.values.events.at(-1) === null, "a value of theirs is still shown");
        }
        const store = await env.platform().openStore(`sce-node/${SERVER}/${VIEWER}/${instance}`);
        const kept = await store.restored();
        store.close();
        check(
          kept.membership.incarnation === null && kept.membership.logout === null && kept.values === null,
          `the store kept of whoever signed out ${JSON.stringify(kept)}`,
        );
        check((await fourth.node.signOut()) === null, "nobody stood, and somebody signed out");

        const anew = await addressOf(second);
        check(
          anew.searchParams.get("prompt") === "login" && anew.searchParams.get("max_age") === "0",
          `no new authentication is asked for: ${anew}`,
        );
        await open({ redirect: await comeBack(env, anew, { ago_ms: 3_600_000 }) });
        await second.seen.until(is("not_fresh"), "the word that the provider did not ask again");
        const next = await addressOf(second);
        check(
          next.searchParams.get("nonce") === anew.searchParams.get("nonce") &&
            next.searchParams.get("state") !== anew.searchParams.get("state") &&
            next.searchParams.get("code_challenge") !== anew.searchParams.get("code_challenge"),
          "the offer that stands is not asked for with another state and verifier",
        );
        const [since, shown] = [second.seen.mark(), second.snapshots.mark()];
        await open({ redirect: await comeBack(env, next, { person: "bob" }) });
        await second.seen.until(is("signed_in"), "the word that the next person stands", since);
        await second.snapshots.until((snapshot) => snapshot?.variables.answered === 0, "their own machine", shown);
        // The link was ready before their machine started, which hears of its interruption all the same.
        await env.control.answer(503);
        await second.surface.raise({ name: "look" });
        await untilUncarried(second, 1);
        await env.control.proxy(false);
        await second.snapshots.until((snapshot) => snapshot?.variables.failed === 1, "word of the interruption", shown);
      } finally {
        await env.control.proxy(true);
        await env.control.answer(null);
        for (const { node } of pages) await node.close();
      }
    },
  },
  {
    // Point 6: each way a trip ends without anybody signed in is told by its name, and the next
    // address is good; a provider the server does not reach is told once, and the proof is judged
    // when it is reached again; and an answer lost after the code was redeemed signs them in.
    name: "whoever comes back is told what became of it",
    async run(env) {
      const instance = unique(env);
      const page = await pageOf(env, instance);
      const back = async (answer) => {
        const redirect = await comeBack(env, await addressOf(page), { answer });
        const mark = page.seen.mark();
        const returned = await pageOf(env, instance, { redirect });
        return { mark, returned };
      };
      try {
        for (const [error, tell] of [
          ["access_denied", "cancelled"],
          ["login_required", "not_signed_in"],
        ]) {
          const { mark, returned } = await back({ error });
          const event = await page.seen.until(is(tell), tell, mark);
          check(tell === "cancelled" || event.error === error, `not signed in for ${event.error}`);
          await returned.node.close();
        }
        // The server judges five proofs of one offer, and the sixth ends it.
        for (const tell of [...Array(5).fill("proof_refused"), "offer_ended"]) {
          const { mark, returned } = await back({ code: "never-given" });
          await page.seen.until(is(tell), tell, mark);
          await returned.node.close();
        }

        await env.control.provider({ reached: 0 });
        const refused = await refusalOf(() => page.node.signIn());
        check(refused === "provider-away", `a new trip was refused as ${refused}`);
        await env.control.provider({ reached: 1 });
        const address = await addressOf(page);
        const redirect = await comeBack(env, address);
        await env.control.provider({ reached: 0 });
        const mark = page.seen.mark();
        const returned = await pageOf(env, instance, { redirect });
        await page.seen.until(is("provider_away"), "the word that the provider is away", mark);
        const waiting = page.node.signIn();
        await env.control.loseProof();
        await env.control.provider({ reached: 1 });
        const { event } = await waiting;
        check(event?.tell === "signed_in", `whoever asked meanwhile was answered ${JSON.stringify(event)}`);
        check(
          page.seen.events.slice(mark).filter(is("provider_away")).length === 1,
          "the provider was told away more than once",
        );
        await returned.node.close();
      } finally {
        await env.control.provider({ reached: 1 });
        await page.node.close();
      }
    },
  },
  {
    // Point 3: the address is the same while its offer waits, by the page's clock, and another after.
    name: "an address is good while its offer is",
    async run(env) {
      let ahead = 0;
      const page = await pageOf(env, unique(env), { platform: aheadBy(env, () => ahead) });
      try {
        const address = await addressOf(page);
        ahead = OFFER_MS / 2;
        check((await addressOf(page)).href === address.href, "the address changed while its offer waited");
        ahead = OFFER_MS;
        const next = await addressOf(page);
        check(
          next.searchParams.get("nonce") !== address.searchParams.get("nonce"),
          "the address of an offer whose time is over was given again",
        );
      } finally {
        await page.node.close();
      }
    },
  },
  {
    // Points 7 and 8: whoever opens the browser after a person's time sees nothing of theirs, not
    // while the server is not reached and not once it is; their store is emptied by the server's
    // word, and what it held is handed back; and the next person's machine is another.
    name: "the next person is shown nothing of the one before",
    async run(env) {
      const instance = unique(env);
      const ann = await signedIn(env, instance);
      let page = null;
      try {
        await ann.surface.raise({ name: "look" });
        await ann.snapshots.until((snapshot) => snapshot?.variables.answered === 1, "answer to the first person");
        await ann.values.until((value) => value !== null, "value of the first person");
        await untilUncarried(ann, 0);
        await env.control.proxy(false);
        await ann.surface.raise({ name: "look" });
        await untilUncarried(ann, 1);
        await ann.node.close();
        await env.control.end(`${VIEWER}/${instance}`);

        page = await pageOf(env, instance);
        await page.seen.until(is("leading"), "lock");
        await new Promise((resolve) => setTimeout(resolve, 500));
        const nothing = () => page.snapshots.events.length === 0 && page.values.events.length === 0;
        check(nothing(), "a page shows what a store kept");
        check(!page.seen.events.some(is("signed_in")), "a person stands whom the server did not answer for");
        const refused = await refusalOf(() => page.node.accept(noteOf(2)));
        check(refused === "unjoined", `an envelope was accepted for whoever is not known: ${refused}`);
        check((await page.node.uncarried()) === 1, "the store let go before the server said so");

        await env.control.proxy(true);
        const over = await page.seen.until(is("person_ended"), "the server's word");
        check(
          over.by === "server" && over.envelopes.length === 1 && over.values.includes(BOARD),
          `what was let go of is not told: ${JSON.stringify(over)}`,
        );
        check(nothing(), "a page showed what it let go of");
        check((await page.node.uncarried()) === 0, "the store kept what is over");

        const bob = await signedIn(env, instance, { person: "bob", from: page });
        const shown = [...page.snapshots.events, ...bob.snapshots.events].filter((snapshot) => snapshot !== null);
        check(
          shown.length > 0 && shown.every(({ variables }) => variables.answered === 0),
          "the next person is shown the machine of the one before",
        );
        await bob.node.close();
      } finally {
        await env.control.proxy(true);
        await page?.node.close();
        await ann.node.close();
      }
    },
  },
  {
    // Point 8, the server's word while they are at work: the machine takes the fence, so its last
    // snapshot counts the request whose outcome is unknown, and nothing is shown after it; and where
    // an instance may act for nobody it does not go on for nobody by itself.
    name: "a person whose time the server ended leaves a last snapshot",
    async run(env) {
      const instance = unique(env);
      const page = await signedIn(env, instance, { person: "ann" });
      try {
        await env.control.proxy(false);
        await page.surface.raise({ name: "look" });
        await untilUncarried(page, 1);
        await env.control.end(`${VIEWER}/${instance}`);
        await env.control.proxy(true);
        const over = await page.seen.until(is("person_ended"), "the server's word");
        check(over.by === "server" && over.envelopes.length === 1, `told as ${JSON.stringify(over)}`);
        check(endsWith(page.snapshots.events, 1), "the last snapshot does not say what is undone");
        check(!page.seen.events.some(is("fenced")), "a person's end was told as an instance's fence");
        await new Promise((resolve) => setTimeout(resolve, 500));
        const kept = await env.platform().openStore(`sce-node/${SERVER}/${VIEWER}/${instance}`);
        const { incarnation } = await kept.membership();
        kept.close();
        check(incarnation === null, "the node joined for nobody in the person's place");
      } finally {
        await env.control.proxy(true);
        await page.node.close();
      }
    },
  },
  {
    // Point 7: past their time by the page's clock nothing of theirs is shown, and the store keeps it
    // until the server's word: under a clock that was wrong that word is that they stand, which starts
    // a machine anew, with no time a page could count.
    name: "a page whose clock has a person's time over shows nothing until the server answers",
    async run(env) {
      let ahead = 0;
      const instance = unique(env);
      const page = await signedIn(env, instance, { platform: aheadBy(env, () => ahead) });
      try {
        await page.seen.until(is("ready"), "ready server");
        await env.control.proxy(false);
        await page.seen.until(is("interrupted"), "interruption");
        const mark = page.seen.mark();
        ahead = PERSON_MS;
        const refused = await refusalOf(() => page.node.accept(noteOf(3)));
        check(refused === "unjoined", `an envelope was accepted past their time: ${refused}`);
        const over = await page.seen.until(is("person_ended"), "the clock's word", mark);
        check(over.by === "clock" && over.envelopes.length === 0, `told as ${JSON.stringify(over)}`);
        check(endsWith(page.snapshots.events, 0), "the last snapshot was not told before nothing was shown");
        const since = page.snapshots.mark();
        await env.control.proxy(true);
        const event = await page.seen.until(is("signed_in"), "the server's word", mark);
        check(event.for_ms === null, `a clock that was wrong counts ${event.for_ms} ms`);
        await page.snapshots.until((snapshot) => snapshot?.configuration.includes("idle"), "a machine anew", since);
      } finally {
        await env.control.proxy(true);
        await page.node.close();
      }
    },
  },
  {
    // Point 8, the next person's confirmation: what another page's machine asked and the server does
    // not hold yet is carried before the proof is sent; whoever stood is over before the next one is
    // told; and the machine of the next one is another.
    name: "a confirmation carries what waited and then ends whoever stood",
    async run(env) {
      const instance = unique(env);
      const ann = await signedIn(env, instance);
      let bob = null;
      try {
        const redirect = await comeBack(env, await addressOf(ann), { person: "bob" });
        check(!ann.snapshots.events.includes(null), "the trip of the next one ended whoever stands");
        await ann.seen.until(is("ready"), "ready server");
        await env.control.proxy(false);
        await ann.seen.until(is("interrupted"), "interruption");
        await ann.surface.raise({ name: "look" });
        await untilUncarried(ann, 1);
        const mark = ann.seen.mark();
        await env.control.proxy(true);
        bob = await pageOf(env, instance, { redirect });
        const next = await ann.seen.until(is("signed_in"), "the next person", mark);
        const told = ann.seen.events.slice(mark);
        const over = told.find(is("person_ended"));
        check(
          over?.by === "confirmation" && over.envelopes.length === 0 && told.indexOf(over) < told.indexOf(next),
          `what waited was not carried first: ${JSON.stringify(over)}`,
        );
        const none = ann.snapshots.events.indexOf(null);
        check(none > 0, "no snapshot was told before nothing was shown");
        await ann.snapshots.until((snapshot) => snapshot !== null, "machine of the next person", none);
        const theirs = ann.snapshots.events.slice(none + 1);
        check(
          theirs.every((snapshot) => snapshot?.variables.answered === 0 && snapshot.variables.failed === 0),
          `the machine of the one before went on: ${JSON.stringify(theirs)}`,
        );
      } finally {
        await env.control.proxy(true);
        await bob?.node.close();
        await ann.node.close();
      }
    },
  },
  {
    // D5 and D11: what the machine sends before the node is joined waits in its order and is carried
    // once it is, though the store's refusal reaches the node only after the join did.
    name: "what a machine sends before the join is carried after it",
    async run(env) {
      const platform = env.platform();
      let joins;
      const joined = new Promise((resolve) => {
        joins = resolve;
      });
      const refused = recorder();
      const openStore = async (name) => {
        const store = await platform.openStore(name);
        const accept = async (...asked) => {
          const number = await store.accept(...asked);
          if (number === null) {
            refused.onEvent({ tell: "refused" });
            await joined;
          }
          return number;
        };
        return { ...store, accept };
      };
      const page = await pageOf(env, unique(env), {
        platform: { ...platform, openStore },
        person: "accepted",
      });
      try {
        // Before the node had an exchange answered, and so before its join.
        await page.seen.until(is("leading"), "lock");
        await page.surface.raise({ name: "look" });
        await refused.until(is("refused"), "refusal of the store");
        await page.seen.until(is("joined"), "a join for nobody");
        joins();
        await page.snapshots.until((snapshot) => snapshot?.variables.answered === 1, "answer to what waited");
        check(refused.events.length === 1, `the store refused ${refused.events.length} times`);
      } finally {
        joins();
        await page.node.close();
      }
    },
  },
  {
    // Where an instance may act for nobody, its machine runs before anybody signs in: the person's
    // is another, and the one before takes a fence, being nobody's. Whoever signs out leaves nobody.
    name: "a person signs in where an instance acts for nobody",
    async run(env) {
      const instance = unique(env);
      const page = await pageOf(env, instance, { person: "accepted" });
      try {
        await page.seen.until(is("joined"), "a join for nobody");
        await page.surface.raise({ name: "look" });
        await page.snapshots.until((snapshot) => snapshot?.variables.answered === 1, "answer to nobody");
        const ann = await signedIn(env, instance, { person: "ann", from: page });
        check(page.seen.events.some(is("fenced")), "the end of the machine before is not told");
        check(!page.seen.events.some(is("person_ended")), "a person ended where nobody stood");
        const none = page.snapshots.events.indexOf(null);
        check(none > 0, "the machine that acted for nobody was not ended");
        await page.snapshots.until((snapshot) => snapshot?.variables.answered === 0, "the person's machine", none);
        await ann.node.signOut({ discard: true });
        await page.seen.until(is("signed_out"), "the word that they signed out");
        check(page.snapshots.events.at(-1) === null, "a machine is shown after they signed out");
        await ann.node.close();
      } finally {
        await page.node.close();
      }
    },
  },
  {
    // Point 9: without a network, and with a request the server does not hold, a sign-out is refused
    // with their number unless the page says that it may go; then it lets go at once, and hands back
    // what is undone. A page that takes the lock after it finds nobody.
    name: "a sign-out lets go here without a network",
    async run(env) {
      const instance = unique(env);
      const page = await signedIn(env, instance);
      let next = null;
      try {
        await env.control.proxy(false);
        await page.surface.raise({ name: "look" });
        await untilUncarried(page, 1);
        let refused = null;
        try {
          await page.node.signOut();
        } catch (error) {
          refused = error;
        }
        check(refused?.code === "uncarried" && refused.count === 1, `the sign-out was refused as ${refused}`);
        check(!page.snapshots.events.includes(null), "a refused sign-out ended what is shown");
        const logout = await page.node.signOut({ discard: true });
        check(typeof logout === "string", "without a network nobody knows where the provider signs them out");
        const out = await page.seen.until(is("signed_out"), "the word that they signed out");
        check(out.envelopes.length === 1, `what is undone is not told: ${out.envelopes.length}`);
        check(endsWith(page.snapshots.events, 1), "the last snapshot does not say what is undone");
        await page.node.close();
        next = await pageOf(env, instance);
        await next.seen.until(is("person_needed"), "the word that a person is needed");
      } finally {
        await env.control.proxy(true);
        await next?.node.close();
        await page.node.close();
      }
    },
  },
  {
    // Point 9: everything a person's machine sent is counted in one place, the store, so a sign-out
    // asked in the turn of the event that sent it counts all of it, and lets go of none unasked.
    name: "a sign-out counts what the machine sent just before",
    async run(env) {
      const page = await signedIn({ ...env, kitMachine: sending(4) }, unique(env));
      try {
        await env.control.proxy(false);
        page.surface.raise({ name: "look" });
        let refused = null;
        try {
          await page.node.signOut();
        } catch (error) {
          refused = error;
        }
        check(refused?.code === "uncarried" && refused.count === 4, `refused as ${refused} of ${refused?.count}`);
        check((await page.node.uncarried()) === 4, "the store does not hold what the machine sent");
        await page.node.signOut({ discard: true });
        const out = await page.seen.until(is("signed_out"), "the word that they signed out");
        check(out.envelopes.length === 4, `what is undone is not told whole: ${out.envelopes.length}`);
      } finally {
        await env.control.proxy(true);
        await page.node.close();
      }
    },
  },
];

/** Run every case on `env`, one after another, and answer a row of each. */
export async function runKit(env) {
  const rows = [];
  for (const kitCase of CASES) {
    const started = Date.now();
    try {
      await kitCase.run(env);
      rows.push({ name: kitCase.name, pass: true, seconds: (Date.now() - started) / 1000 });
    } catch (error) {
      rows.push({
        name: kitCase.name,
        pass: false,
        error: String(error?.stack ?? error),
        seconds: (Date.now() - started) / 1000,
      });
    }
  }
  return { host: env.host, rows };
}

/** Print `report` and answer the exit status: 0 when every case passed, 1 otherwise. */
export function printReport(report, log = console.log) {
  let failed = 0;
  for (const row of report.rows) {
    log(`${row.pass ? "pass" : "FAIL"} ${row.name} (${row.seconds.toFixed(1)}s)`);
    if (!row.pass) {
      failed += 1;
      log(`     ${row.error.split("\n").join("\n     ")}`);
    }
  }
  log(`${report.host}: ${report.rows.length - failed} of ${report.rows.length} cases passed`);
  return failed === 0 && report.rows.length > 0 ? 0 : 1;
}
