// Builds the suites into a Worker, runs them inside workerd with crypto's
// vectors of the ports, and prints what they say.
//
// The vectors are read here, where the files are, and posted to the Worker
// whole: every file under each directory of the ports, as its case and its
// text, so a vector added since the last build is answered with the others.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, which is where
// `npm install miniflare` ran. The wasm-bindgen on the PATH must be the version in
// Cargo.lock, and says so where it is not.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

// The directories of crypto's vectors the ports answer.
const PORTS = [
  "sign",
  "verify",
  "seal",
  "open",
  "agree",
  "agreement-public",
  "push-seal",
  "push-open",
  "coded-seal",
  "coded-open",
  "open-earlier",
];

const WORKER = `
import { conformance, initSync } from "./suite.js";
import module from "./suite_bg.wasm";
initSync({ module });
export default {
  async fetch(request) {
    return new Response(await conformance(await request.text()));
  },
};`;

const vectors = join(import.meta.dirname, "..", "..", "..", "vectors", "crypto");
const cases = [];
for (const port of PORTS) {
  const directory = join(vectors, port);
  if (!existsSync(directory)) continue;
  for (const file of readdirSync(directory, { recursive: true }).sort()) {
    const name = String(file).split("\\").join("/");
    if (!name.endsWith(".json") || name.split("/").some((part) => part.startsWith("."))) continue;
    cases.push([`${port}/${name.slice(0, -".json".length)}`, readFileSync(join(directory, name), "utf8")]);
  }
}

const built = execFileSync(
  "cargo",
  ["build", "--example", "webcrypto_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*webcrypto_worker\.wasm"/)[0];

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
    const answered = await worker.dispatchFetch("http://localhost/", { method: "POST", body: JSON.stringify(cases) });
    console.log(await answered.text());
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}
