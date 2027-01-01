// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The origin the kit runs at: one loopback server that serves the page, the shell, the kit, the
// module and the page's surface, and passes `/sce-mesh/` to the binding's servers, which it
// starts, so that the page's exchanges are of the origin that served it (docs/adr/0117, D9): the
// exchanges of the open machine `viewer` to the server of the chain (`sce-browser-node-kit-server`,
// D11), as a deployment's front passes each machine's to the server that binds it, and every other
// to the echo server (`https_echo`). The request goes on with the `Host` it came with, which is
// the target URI the page signed.
//
//   POST /kit/proxy?open=0|1   fail every exchange at the transport from now on, or stop
//   POST /kit/answer?status=N  answer every exchange with the status N, and pass none on to the
//                              server, from now on; with no N, stop
//   POST /kit/end?member=M     end the incarnation the member M (`<machine>/<id>`) stands under,
//                              as a lease that runs out ends it, and answer with what the server
//                              that binds the machine printed of it
//   POST /kit/provider?...     the identity provider of the server of the chain, whose answer is
//                              what that server printed (docs/adr/0117, the amendment of
//                              2026-12-27): `nonce`, `code_challenge`, `person` and `ago_ms` have it
//                              give the code of an address, `reached=0|1` has the server not reach
//                              it from now on, or again
//   POST /kit/lose             lose the answer of the next exchange that carries a proof the server
//                              takes
//   POST /kit/spoil?after=N&how=cut|change
//                              the next download of a blob ends after N bytes of its answer, or has
//                              the byte after them changed (docs/adr/0153, D5 and D6)
//   GET  /kit/server           what the echo server printed when it started
//   GET  /kit/chain            what the server of the chain printed when it started
//   POST /kit/result           the page's report, which `result` resolves with

import http from "node:http";
import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import readline from "node:readline";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".wasm": "application/wasm",
};

/** The open machine whose exchanges go to the server of the chain (D11). */
const CHAIN_OPEN = "viewer";

/** How long a download that is cut stands still first, so that whoever reads it has what came. */
const CUT_MS = 300;

/**
 * Hand on `answer`, a download, as `response`, spoiled as `how` says `after` so many bytes of it: cut
 * there, or the next byte changed.
 */
function spoil(answer, request, response, { after, how }) {
  let at = 0;
  answer.on("data", (chunk) => {
    const here = after - at;
    at += chunk.length;
    if (here < 0 || here >= chunk.length) {
      // Past the cut nothing is handed on.
      if (here >= 0 || how === "change") response.write(chunk);
      return;
    }
    if (how === "change") {
      const changed = Buffer.from(chunk);
      changed[here] ^= 1;
      response.write(changed);
    } else {
      response.write(chunk.subarray(0, here));
      setTimeout(() => request.socket.destroy(), CUT_MS);
    }
  });
  answer.on("end", () => {
    if (how === "change") response.end();
  });
}

/**
 * Start the server `binary`: what it printed when it started, `ask(line)`, which gives it the
 * command `line` and answers the line it printed of it, and `close()`.
 */
async function startServer(binary) {
  const server = spawn(binary, [], { stdio: ["pipe", "pipe", "inherit"] });
  const exited = new Promise((resolve) => server.on("exit", (code) => resolve(code)));
  // The server's lines after the first, each the answer to the oldest command not yet answered.
  const lines = readline.createInterface({ input: server.stdout });
  const asked = [];
  const printed = await Promise.race([
    new Promise((resolve) => lines.once("line", resolve)),
    exited.then((code) => {
      throw new Error(`the server ${binary} exited (${code}) before it printed where it listens`);
    }),
  ]);
  lines.on("line", (line) => asked.shift()?.(line));
  return {
    started: JSON.parse(printed),
    ask: (command) =>
      new Promise((resolve) => {
        asked.push(resolve);
        server.stdin.write(`${command}\n`);
      }),
    async close() {
      server.stdin.end();
      server.kill();
      await exited;
    },
  };
}

/**
 * Start `echo` (the echo server's binary), `chain` (the chain's server's), and the origin in
 * front of them; `glue` is the web glue, `surface` the directory of the page's surface.
 */
export async function serveKit({ echo, chain, glue = null, surface = null }) {
  const servers = { echo: await startServer(echo) };
  try {
    servers.chain = await startServer(chain);
  } catch (error) {
    await servers.echo.close();
    throw error;
  }
  const started = servers.echo.started;
  /** The server that binds `machine`. */
  const serverOf = (machine) => (machine === CHAIN_OPEN ? servers.chain : servers.echo);
  const end = (member) => serverOf(member.split("/")[0]).ask(`end ${member}`);
  /** What the identity provider of the chain's server is asked by `query`, a map of its words. */
  const provider = (query) => {
    const word = (name) => String(query.get(name) ?? "");
    return servers.chain.ask(
      query.has("reached")
        ? `provider ${word("reached") === "0" ? "away" : "here"}`
        : ["authorize", "nonce", "code_challenge", "person", "ago_ms"]
            .map((name, at) => (at === 0 ? name : word(name)))
            .join(" "),
    );
  };

  let open = true;
  let answer = null;
  let losing = false;
  let spoiling = null;
  let received;
  const result = new Promise((resolve) => {
    received = resolve;
  });
  // Only these directories, and only a file directly in one, by name.
  const served = {
    "/js/": path.join(here, "..", "js"),
    "/kit/": here,
    ...(glue ? { "/pkg/": glue } : {}),
    ...(surface ? { "/surface/": surface } : {}),
  };

  const origin = http.createServer((request, response) => {
    const { pathname, searchParams } = new URL(request.url, "http://127.0.0.1");
    if (pathname.startsWith("/sce-mesh/")) {
      if (!open) {
        request.socket.destroy();
        return;
      }
      if (answer !== null) {
        request.resume();
        response.writeHead(answer).end();
        return;
      }
      // `/sce-mesh/1/<machine>/...` and `/sce-mesh/login/<machine>`: the server that binds it.
      const machine = pathname.split("/")[3] ?? "";
      const upstream = http.request(
        {
          host: "127.0.0.1",
          port: serverOf(machine).started.port,
          method: request.method,
          path: request.url,
          headers: request.headers,
        },
        (answer) => {
          if (proves && losing && answer.statusCode === 200) {
            // The server did what it was asked, and whoever asked is not told.
            losing = false;
            answer.resume();
            request.socket.destroy();
            return;
          }
          response.writeHead(answer.statusCode, answer.headers);
          if (spoiling !== null && request.method === "GET" && pathname.includes("/blobs/")) {
            spoil(answer, request, response, spoiling);
            spoiling = null;
            return;
          }
          answer.pipe(response);
        },
      );
      let proves = false;
      request.once("data", (chunk) => {
        // A proof is a JSON object, and no envelope begins as one.
        proves = chunk[0] === 0x7b;
      });
      upstream.on("error", () => request.socket.destroy());
      response.on("close", () => upstream.destroy());
      request.pipe(upstream);
      return;
    }
    if (request.method === "POST" && pathname === "/kit/proxy") {
      open = searchParams.get("open") !== "0";
      response.writeHead(204).end();
      return;
    }
    if (request.method === "POST" && pathname === "/kit/answer") {
      const status = Number(searchParams.get("status"));
      answer = Number.isInteger(status) && status > 0 ? status : null;
      response.writeHead(204).end();
      return;
    }
    if (request.method === "POST" && pathname === "/kit/end") {
      end(searchParams.get("member") ?? "").then((line) => {
        response.writeHead(200, { "content-type": "application/json" });
        response.end(line);
      });
      return;
    }
    if (request.method === "POST" && pathname === "/kit/provider") {
      provider(searchParams).then((line) => {
        response.writeHead(200, { "content-type": "application/json" });
        response.end(line);
      });
      return;
    }
    if (request.method === "POST" && pathname === "/kit/lose") {
      losing = true;
      response.writeHead(204).end();
      return;
    }
    if (request.method === "GET" && pathname === "/kit/server") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify(started));
      return;
    }
    if (request.method === "POST" && pathname === "/kit/spoil") {
      spoiling = { after: Number(searchParams.get("after")), how: searchParams.get("how") };
      response.writeHead(204).end();
      return;
    }
    if (request.method === "GET" && pathname === "/kit/chain") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify(servers.chain.started));
      return;
    }
    if (request.method === "POST" && pathname === "/kit/result") {
      const body = [];
      request.on("data", (chunk) => body.push(chunk));
      request.on("end", () => {
        response.writeHead(204).end();
        received(Buffer.concat(body).toString("utf8"));
      });
      return;
    }
    if (request.method === "GET" && pathname === "/") {
      response.writeHead(200, { "content-type": TYPES[".html"] });
      response.end(readFileSync(path.join(here, "page.html")));
      return;
    }
    for (const [prefix, directory] of Object.entries(served)) {
      const name = pathname.startsWith(prefix) ? pathname.slice(prefix.length) : null;
      if (request.method === "GET" && name && name === path.basename(name)) {
        const file = path.join(directory, name);
        if (existsSync(file)) {
          response.writeHead(200, {
            "content-type": TYPES[path.extname(file)] ?? "application/octet-stream",
          });
          response.end(readFileSync(file));
          return;
        }
      }
    }
    response.writeHead(404).end();
  });
  await new Promise((resolve) => origin.listen(0, "127.0.0.1", resolve));

  return {
    origin: `http://127.0.0.1:${origin.address().port}`,
    server: started,
    chain: servers.chain.started,
    result,
    setOpen(value) {
      open = value;
    },
    setAnswer(status) {
      answer = status;
    },
    loseProof() {
      losing = true;
    },
    spoil(how) {
      spoiling = how;
    },
    end,
    provider: (words) => provider(new Map(Object.entries(words))),
    async close() {
      origin.closeAllConnections?.();
      await new Promise((resolve) => origin.close(resolve));
      await servers.echo.close();
      await servers.chain.close();
    },
  };
}
