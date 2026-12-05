// Builds the suite into a module for Deno, runs it over a store in memory, and
// prints what it says.
//
// The wasm-bindgen on the PATH must be the version in Cargo.lock, and says so where
// it is not.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const built = execFileSync(
  "cargo",
  ["build", "--example", "deno_kv_suite", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*deno_kv_suite\.wasm"/)[0]);

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", wasm]);
  const { conformance, initSync, refusals } = await import(pathToFileURL(join(out, "suite.js")));
  initSync({ module: readFileSync(join(out, "suite_bg.wasm")) });

  using kv = await Deno.openKv(":memory:");
  console.log(await conformance(kv));

  using other = await Deno.openKv(":memory:");
  await other.set(["other"], "text");
  const expected = [/Refused.*too large/, /Refused.*a value is no bytes/, /Refused.*a value is no bytes/];
  const told = await refusals(other);
  if (!expected.every((pattern, at) => pattern.test(told[at]))) console.log(told);
  await other.delete(["other"]);
  await other.set([1], new Uint8Array());
  const key = (await refusals(other))[2];
  if (!/Refused.*a key has a part that is no text/.test(key)) console.log(key);
} finally {
  rmSync(out, { recursive: true });
}
