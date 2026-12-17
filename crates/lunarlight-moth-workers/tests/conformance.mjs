// Builds the example `conformance_worker`, the application every host is held to, into
// a Worker, with this crate's worker.js as its main module, runs it inside workerd,
// and asks it the shared suite of vectors/moth/hosts/ over HTTP; prints that it
// conforms, or each answer that was not the one its case expects.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, as tests/workerd.mjs
// finds it.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { conform, listening, overHttp, said } from "../../lunarlight-moth/tests/hosts.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_worker\.wasm"/)[0]);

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
  // A port that is free, which Miniflare is then told to listen on.
  const port = await new Promise((found) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => found(port));
    });
  });
  const worker = new Miniflare({
    host: "127.0.0.1",
    port,
    modules: [
      { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
      { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
      { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
      ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
    ],
    d1Databases: ["DB"],
    compatibilityDate: "2026-07-01",
    // No request's `cf` is fetched from the network, nor cached in .wrangler/
    // in the crate, as the suite reads none of it.
    cf: false,
    // What the Worker writes to its console goes to the standard error, so that the
    // standard output holds what this script says alone.
    handleRuntimeStdio(stdout, stderr) {
      stdout.pipe(process.stderr);
      stderr.pipe(process.stderr);
    },
  });
  try {
    await worker.ready;
    const send = overHttp(port);
    await listening(send);
    said(await conform(send));
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}
