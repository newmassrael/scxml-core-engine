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
//
// Each case answers nothing or throws why; `runKit` answers one row per case.

import { startNode, NodeRefused } from "../js/node.mjs";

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
        check((await store.keepNonce("n1")).nonce === "n1", "the first nonce was not kept");
        check((await store.keepNonce("n2")).nonce === "n1", "a second nonce took the first's place");
        // A stand-in for the module's numbering: the number, after the bytes.
        const numbering = (bytes, n) => Uint8Array.from([...bytes, n]);
        check(
          (await store.accept(envelopeOf(8), numbering)) === null,
          "a request was accepted under no incarnation",
        );
        check((await store.outbox()).length === 0, "the store kept a request it did not accept");
        const other = await store.keepOffer("5", "n2");
        check(
          !other.recorded && other.kept.incarnation === null && other.kept.nonce === "n1",
          "an offer to a join the store does not wait on was kept",
        );
        const taken = await store.keepOffer("5", "n1");
        check(
          taken.recorded && taken.kept.incarnation === "5" && taken.kept.nonce === null,
          `the offer to the join the store waits on was not kept: ${JSON.stringify(taken)}`,
        );
        check((await store.keepNonce("n3")).incarnation === "5", "a nonce was kept beside an incarnation");
        const again = await store.keepOffer("6", null);
        check(!again.recorded && again.kept.incarnation === "5", "an offer took an incarnation's place");
        await store.accept(envelopeOf(9), numbering);
        await store.accept(envelopeOf(10), numbering);
        const accepted = await store.outbox();
        check(
          accepted.length === 2 &&
            accepted.every((entry, at) => entry.incarnation === "5" && entry.sequence === at + 1) &&
            accepted.every((entry, at) => entry.bytes[entry.bytes.length - 1] === at + 1),
          `what was accepted is not numbered within the incarnation: ${JSON.stringify(accepted)}`,
        );
        const stale = await store.keepFenced("4");
        check(
          !stale.ended && stale.kept.incarnation === "5" && (await store.outbox()).length === 2,
          "the fence of another incarnation let go of the store's",
        );
        const fenced = await store.keepFenced("5");
        check(
          fenced.ended && fenced.kept.incarnation === null && fenced.kept.nonce === null,
          "the fence of the store's incarnation did not let go of it",
        );
        check(
          fenced.dropped.length === 2 && (await store.outbox()).length === 0,
          "what was accepted under the incarnation a fence ended is still kept",
        );
        await store.keepNonce("n4");
        await store.keepOffer("6", "n4");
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
        await store.keepNonce("n1");
        await store.keepValues("h0", [["board", { id: 0 }]]);
        check((await store.restored()).values === null, "values were kept under no incarnation");
        await store.keepOffer("5", "n1");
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
        const stale = await store.keepFenced("4");
        check(
          !stale.ended && (await store.restored()).values !== null,
          "the fence of another incarnation deleted the values",
        );
        const fenced = await store.keepFenced("5");
        check(
          fenced.ended && fenced.values.length === 1 && fenced.values[0] === "board",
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
    // the same way. Then the incarnation ends while the node cannot reach its server: the fence
    // (412) ends the request it held, its outcome unknown, the node joins anew, and under the new
    // incarnation a request is answered and the value moves again.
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
        const asked = snapshots.mark();
        await page.raise({ name: "look" });
        await snapshots.until((snapshot) => !resting(snapshot), "request while unreachable", asked);
        await seen.until(is("interrupted"), "interruption");
        const ended = await env.control.end(`${VIEWER}/${instance}`);
        check(ended.incarnations === 1, `the server ended ${JSON.stringify(ended)}`);
        const mark = seen.mark();
        await env.control.proxy(true);
        const fenced = await seen.until(is("fenced"), "fence", mark);
        check(fenced.envelopes.length === 1, `the fence told ${fenced.envelopes.length} requests`);
        await snapshots.until(holding({ answered: 1, failed: 1 }), "end of the fenced request");
        const joined = await seen.until(is("joined"), "incarnation after the fence", mark);
        check(joined.incarnation !== first.incarnation, "the node joined under the incarnation that ended");

        await page.raise({ name: "look" });
        await snapshots.until(holding({ answered: 2, failed: 1 }), "answer under the new incarnation");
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
