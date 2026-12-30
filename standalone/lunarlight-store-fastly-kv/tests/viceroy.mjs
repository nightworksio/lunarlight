// Builds the race example into a Compute program, serves it with Viceroy over the empty
// KV store tests/viceroy.toml links it to, and runs tests/service.rs against it, its
// writers one at a time, as that file says why. Its answer is the test's.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { join } from "node:path";

import { started } from "../../../crates/lunarlight-testkit/node/ports.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "race", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*race\.wasm"/)[0]);

const config = join(crate, "tests", "viceroy.toml");
let host;
try {
  // Viceroy, told to listen on a free port and asked until it answers. The first
  // question writes a key of its own, which no key of the test's is.
  const serve = (port) =>
    (host = spawn("viceroy", ["serve", "-C", config, "--addr", `127.0.0.1:${port}`, wasm], {
      cwd: crate,
      stdio: ["ignore", "ignore", "inherit"],
    }));
  const { port } = await started(serve, (port) => fetch(`http://127.0.0.1:${port}/started/1`));
  const test = spawnSync("cargo", ["nextest", "run", "--locked", "--run-ignored", "only", "--test", "service"], {
    cwd: crate,
    stdio: "inherit",
    env: { ...process.env, LUNARLIGHT_FASTLY_SERVICE: `http://127.0.0.1:${port}`, LUNARLIGHT_FASTLY_ONE_AT_A_TIME: "1" },
  });
  if (test.error) throw test.error;
  process.exitCode = test.status ?? 1;
} finally {
  host?.kill();
}
