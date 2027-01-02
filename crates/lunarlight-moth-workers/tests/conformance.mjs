// Builds the example `conformance_worker`, the application every host is held to, into
// a Worker, with this crate's worker.js as its main module, runs it inside workerd,
// and asks it the shared suite of vectors/moth/hosts/ over HTTP, then for a body
// without end, whose source is to hear that it is let go of, for a body that trickles
// in past its time, answered 408 and let go of too, and for a job its answer wakes,
// which is to run at its instant and the work after it then; prints that it conforms,
// or each answer that was not the one its case expects.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, as tests/workerd.mjs
// finds it.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { conform, leaving, listening, Lost, onFreePort, overHttp, said, talking, waking, wakingLeft } from "../../lunarlight-moth/tests/hosts.mjs";
import { coldStart, inTurn } from "../../lunarlight-moth-fetch-handler/tests/at-once.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_worker\.wasm"/)[0]);

// What a request says that is given a body without end, and what its source writes to
// the console once it is let go of; and the same of a body that trickles in, a byte a
// second.
const ENDLESS = "x-endless";
const LET_GO = "the endless body was let go of";
const TRICKLING = "x-trickling";
const TRICKLE_GONE = "the trickling body was let go of";

// The main module of the tests, in front of worker.js: it hands each event on as it is,
// but for the requests that ask for a body without end or one that trickles in, whose
// sources are this module's, so that it hears whether the glue lets go of a body it
// reads no further.
const watch = `import worker from "./worker.js";
export * from "./worker.js";

const endless = () =>
  new ReadableStream({
    pull: (body) => body.enqueue(new Uint8Array(16)),
    cancel: () => console.log("${LET_GO}"),
  });

const trickling = () => {
  let sending;
  return new ReadableStream({
    start: (body) => {
      sending = setInterval(() => body.enqueue(new Uint8Array(1)), 1000);
    },
    cancel: () => {
      clearInterval(sending);
      console.log("${TRICKLE_GONE}");
    },
  });
};

const sourced = (request) => {
  if (request.headers.has("${ENDLESS}")) return new Request(request, { body: endless() });
  if (request.headers.has("${TRICKLING}")) return new Request(request, { body: trickling() });
  return request;
};

export default {
  ...worker,
  fetch: (request, env, ctx) => worker.fetch(sourced(request), env, ctx),
};
`;

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "app", wasm]);
  // The JavaScript a crate writes inline is a module of its own under snippets/,
  // which app.js imports.
  const snippets = existsSync(join(out, "snippets"))
    ? readdirSync(join(out, "snippets"), { recursive: true })
        .filter((path) => path.endsWith(".js"))
        .map((path) => join("snippets", path))
    : [];
  let log = "";
  // The Worker inside workerd, which Miniflare is told to serve on a free port.
  // Where workerd does not start, as when the port went to another socket before it
  // was bound, the Worker is served again on another port.
  const { port, worker } = await onFreePort(async (port) => {
    const worker = new Miniflare({
      host: "127.0.0.1",
      port,
      modules: [
        { type: "ESModule", path: "watch.js", contents: watch },
        { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
        { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
        { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
        ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
      ],
      d1Databases: ["DB"],
      r2Buckets: ["FILES"],
      compatibilityDate: "2026-07-01",
      // No request's `cf` is fetched from the network, nor cached in .wrangler/
      // in the crate, as the suite reads none of it.
      cf: false,
      // What the Worker writes to its console goes to the standard error, so that the
      // standard output holds what this script says alone, and is kept for the suite.
      handleRuntimeStdio(...outputs) {
        for (const output of outputs) {
          output.pipe(process.stderr);
          output.on("data", (part) => {
            log += part;
          });
        }
      },
    });
    try {
      await worker.ready;
    } catch (error) {
      await worker.dispose().catch(() => {});
      throw new Lost(String(error));
    }
    return { port, worker };
  });
  try {
    const send = overHttp(port);
    // Several at once, before anything started the application, and for one turn that one
    // at a time has: with nothing wrong, one that has the turn cut, and one that waits.
    const atOnce = await coldStart(send);
    for (const at of [undefined, 1, 9]) atOnce.push(...(await inTurn(send, [], port, at)));
    await listening(send);
    const failures = await conform(send, { unwinds: false, packs: false, leave: leaving(port, () => log) });
    failures.push(...atOnce, ...(await talking(port)));
    // A handler that refuses a body past its bound reads no more of it, and its source
    // is told so.
    const headers = [["host", "localhost"], ["transfer-encoding", "chunked"], [ENDLESS, "1"]];
    const over = await send({ method: "POST", path: "/measured", headers, body: "" });
    if (over.status !== 413) failures.push(`a body without end: ${over.status}, not 413`);
    for (let tried = 0; tried < 50 && !log.includes(LET_GO); tried++) await sleep(100);
    if (!log.includes(LET_GO)) failures.push("the source of a body that is read no further is not told so");
    // A body that trickles in past the five seconds the application reads one in is
    // answered 408, and its source is told it is let go of.
    const trickled = [["host", "localhost"], ["transfer-encoding", "chunked"], [TRICKLING, "1"]];
    const late = await send({ method: "POST", path: "/echo", headers: trickled, body: "" });
    if (late.status !== 408) failures.push(`a body that trickles in past its time: ${late.status}, not 408`);
    for (let tried = 0; tried < 50 && !log.includes(TRICKLE_GONE); tried++) await sleep(100);
    if (!log.includes(TRICKLE_GONE)) failures.push("the source of a body that trickled in past its time is not told so");
    // A job an answer wakes, and the one that wakes, run at their instants, within the
    // request's `waitUntil`, and the work after them then.
    failures.push(...(await waking(send, () => log)), ...(await wakingLeft(send, () => log)));
    said(failures);
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}
