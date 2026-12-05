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

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const WORKER = `
import { DurableObject } from "cloudflare:workers";
import { conformance, initSync } from "./suite.js";
import module from "./suite_bg.wasm";
initSync({ module });
export class Kept extends DurableObject {
  conformance() {
    return conformance(this.ctx.storage);
  }
}
export default {
  async fetch(request, env) {
    return new Response(await env.KEPT.get(env.KEPT.idFromName("suite")).conformance());
  },
};`;

const built = execFileSync(
  "cargo",
  ["build", "--example", "durable_object_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*durable_object_worker\.wasm"/)[0];

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", JSON.parse(wasm)]);
  const worker = new Miniflare({
    modules: [
      { type: "ESModule", path: "worker.js", contents: WORKER },
      { type: "ESModule", path: "suite.js", contents: readFileSync(join(out, "suite.js"), "utf8") },
      { type: "CompiledWasm", path: "suite_bg.wasm", contents: readFileSync(join(out, "suite_bg.wasm")) },
    ],
    durableObjects: { KEPT: { className: "Kept", useSQLite: true } },
    compatibilityDate: "2026-07-01",
    cf: false,
  });
  try {
    console.log(await (await worker.dispatchFetch("http://localhost/")).text());
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}
