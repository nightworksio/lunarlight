// Builds the checks into a Worker, runs them inside workerd over a binding of
// the test's own, and prints what they say.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, which is where
// `npm install miniflare` ran. The wasm-bindgen on the PATH must be the version in
// Cargo.lock, and says so where it is not.
//
// Workers AI is reached through Cloudflare's network alone, so the binding is the
// test's: each model answers as Workers AI's do, its inputs checked as it reads them.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const WORKER = `
import { conformance, initSync } from "./suite.js";
import module from "./suite_bg.wasm";
initSync({ module });
const AI = {
  async run(model, inputs) {
    switch (model) {
      case "@cf/answers": {
        // The schema alone under json_schema, as Workers AI's JSON Mode takes it.
        const format = inputs.response_format;
        const handed = inputs.max_tokens === 16 && format?.type === "json_schema" && format.json_schema?.type === "object";
        return { response: { priority: handed ? "high" : "low" }, usage: { prompt_tokens: 4, completion_tokens: 2 } };
      }
      case "@cf/busy":
        throw new Error("3040: Capacity temporarily exceeded, please try again.");
      case "@cf/unmet":
        throw new Error("JSON Mode couldn't be met");
      case "@cf/rambles":
        return { response: "Sure, here it is." };
      case "@cf/throws-text":
        throw "5007: No such model";
      default:
        throw 7;
    }
  },
};
export default {
  async fetch() {
    return new Response(await conformance(AI));
  },
};`;

const built = execFileSync(
  "cargo",
  ["build", "--example", "llm_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*llm_worker\.wasm"/)[0];

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", JSON.parse(wasm)]);
  const worker = new Miniflare({
    modules: [
      { type: "ESModule", path: "worker.js", contents: WORKER },
      { type: "ESModule", path: "suite.js", contents: readFileSync(join(out, "suite.js"), "utf8") },
      { type: "CompiledWasm", path: "suite_bg.wasm", contents: readFileSync(join(out, "suite_bg.wasm")) },
    ],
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
