// Builds the suite into a Worker, runs it inside workerd, and prints what it says.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, which is where
// `npm install miniflare` ran. The wasm-bindgen on the PATH must be the version in
// Cargo.lock, and says so where it is not.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { served } from "../../lunarlight-egress/tests/hosted/service.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const WORKER = `
import { timers } from "./timers.mjs";
import { conformance, initSync } from "./suite.js";
import module from "./suite_bg.wasm";
initSync({ module });
export default {
  async fetch(request) {
    return new Response(await conformance(await request.text(), timers));
  },
};`;

// The module that counts the timers the suite sets, beside the service.
const TIMERS = join(import.meta.dirname, "../../lunarlight-egress/tests/hosted/timers.mjs");

const built = execFileSync(
  "cargo",
  ["build", "--example", "fetch_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*fetch_worker\.wasm"/)[0];

const service = await served();
const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", JSON.parse(wasm)]);
  const worker = new Miniflare({
    modules: [
      { type: "ESModule", path: "worker.js", contents: WORKER },
      { type: "ESModule", path: "timers.mjs", contents: readFileSync(TIMERS, "utf8") },
      { type: "ESModule", path: "suite.js", contents: readFileSync(join(out, "suite.js"), "utf8") },
      { type: "CompiledWasm", path: "suite_bg.wasm", contents: readFileSync(join(out, "suite_bg.wasm")) },
    ],
    compatibilityDate: "2026-07-01",
    cf: false,
  });
  try {
    const answer = await worker.dispatchFetch("http://localhost/", { method: "POST", body: service.url });
    console.log(await answer.text());
  } finally {
    await worker.dispose();
  }
} finally {
  service.end();
  rmSync(out, { recursive: true });
}
