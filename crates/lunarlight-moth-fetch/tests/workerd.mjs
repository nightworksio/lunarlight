// Builds the example `conformance_fetch`, the application every host is held to, into
// one module, serves it as a Worker inside workerd through this crate's fetch.js, the
// same module Node serves, and asks it the shared suite of vectors/moth/hosts/ over
// HTTP, then for the ports a Worker hands in and the jobs a Durable Object of object.js
// runs by its alarm; prints that it conforms, or each answer
// that was not the one its case expects.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, as
// lunarlight-moth-workers' tests find it.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { conform, leaving, listening, Lost, onFreePort, overHttp, said, waking, wakingLeft } from "../../lunarlight-moth/tests/hosts.mjs";
import { coldStart, inTurn } from "../../lunarlight-moth-fetch-handler/tests/at-once.mjs";
import { cut, finished, waitedFor } from "./keys.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_fetch", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_fetch\.wasm"/)[0]);

// The Worker's main module: the glue instantiated once for the isolate, and each
// request handed to fetch.js with the ports the Worker's `env` holds, its client as
// Cloudflare's edge names it, and the event's `waitUntil`. The ports say how a Worker
// serves: it packs what it sends itself, and sends a body of a known length through a
// FixedLengthStream, as moth-workers' tests hold a Worker to.
const main = `import * as app from "./app.js";
import module from "./app_bg.wasm";
import { DurableObject } from "cloudflare:workers";
import { host } from "./fetch.js";
import { object, waker } from "./object.js";

app.initSync({ module });

const portsOf = (env) => ({
  vars: env,
  secret: (name) => env[name],
  fetch: (request) => fetch(request),
  packs: true,
  pipe: (length) => new FixedLengthStream(length),
});

// The jobs an answer woke, kept by an object, whose own application runs them.
export class Woken extends object(DurableObject, app, portsOf) {
  async alarm(info) {
    const { ran, next } = await super.alarm(info);
    console.log("the alarm ran " + ran.map(({ job, failed }) => job + " " + failed) + ", next " + next);
  }
}

// An application for each name a request says it is for, so that each test has a start of
// its own, and an object's where it names one.
const served = new Map();
export default {
  fetch: (request, env, ctx) => {
    const object = request.headers.get("x-object");
    if (object) return env.WAKES.getByName(object).fetch(request);
    const name = request.headers.get("x-application") ?? "";
    if (!served.has(name)) served.set(name, host(app, portsOf(env)));
    return served.get(name).fetch(request, {
      waitUntil: (work) => ctx.waitUntil(work),
      wake: waker(env.WAKES),
      client: request.headers.get("cf-connecting-ip") ?? undefined,
    });
  },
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
  const { port, worker } = await onFreePort(async (port) => {
    const worker = new Miniflare({
      host: "127.0.0.1",
      port,
      modules: [
        { type: "ESModule", path: "main.js", contents: main },
        { type: "ESModule", path: "fetch.js", contents: readFileSync(join(crate, "fetch.js"), "utf8") },
        { type: "ESModule", path: "object.js", contents: readFileSync(join(crate, "object.js"), "utf8") },
        { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
        { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
        ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
      ],
      bindings: { REGION: "eu-west", TOKEN: "hunter2" },
      durableObjects: { WAKES: { className: "Woken", useSQLite: true } },
      compatibilityDate: "2026-07-01",
      cf: false,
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
    // Several at once, of an application nothing started yet, and of one turn that one at a
    // time has: with nothing wrong, with the first of them cut, one that has the turn, and
    // one that waits for it; and the same of a Durable Object.
    const atOnce = [
      ...(await coldStart(send)),
      ...(await coldStart(send, [["x-application", "cut"]], port)),
      ...(await coldStart(send, [["x-object", "cold"]])),
      ...(await coldStart(send, [["x-object", "cut"]], port)),
    ];
    for (const headers of [[], [["x-object", "cold"]]]) {
      for (const at of [undefined, 1, 9]) atOnce.push(...(await inTurn(send, headers, port, at)));
    }
    await listening(send);
    const failures = await conform(send, { unwinds: false, packs: false, files: false, leave: leaving(port, () => log) });
    failures.push(...atOnce);
    const get = (path) => send({ method: "GET", path, headers: [["host", "localhost"]], body: "" });
    const region = await get("/region");
    if (region.body !== "eu-west") failures.push(`the variable a Worker hands in: ${region.status} ${region.body}`);
    const token = await get("/token");
    if (token.body !== "7") failures.push(`the secret a Worker hands in: ${token.status} ${token.body}`);
    const probed = await get("/ports");
    const told = "Ports { .. }\npacks true\nunbound ai unbound: no port `ai` was handed in\nunbound streams unbound: no port `streams` was handed in\nunbound sql(d1) unbound: no port `sql(d1)` was handed in\nunbound sql(pg) unbound: no port `sql(pg)` was handed in\nunbound kv(deno) unbound: no port `kv(deno)` was handed in\nunported unbound true: no port `connect` was handed in\nunported unbound true: no port `checked` was handed in\nunported unbound true: no port `dialled` was handed in\nunbound secret(LATER) unbound: no port `secret(LATER)` was handed in\nunbound secret(REFUSED) unbound: no port `secret(REFUSED)` was handed in";
    if (probed.body !== told) failures.push(`each other port a Worker hands in: ${probed.status} ${JSON.stringify(probed.body)}`);
    // One sent again waits for the first of its key, and the work of one whose client
    // hung up goes on, as it is handed to `waitUntil`; that of any other is cut.
    failures.push(...(await waitedFor(send)), ...(await finished(send, port)), ...(await cut(send, port)));
    if (log.includes("no `waitUntil` is handed in")) failures.push("a Worker that hands in `waitUntil` is told it does not");
    // The jobs an answer and a job wake, kept by the object and run by its alarm.
    failures.push(...(await waking(send, () => log)), ...(await wakingLeft(send, () => log)));
    if (!log.includes("the alarm ran tick false, next undefined")) failures.push("the class that extends the object's is told what its alarm did");
    said(failures);
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}
