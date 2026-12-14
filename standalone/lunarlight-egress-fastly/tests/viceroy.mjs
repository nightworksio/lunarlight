// Builds the suite into a Compute program, runs it in Viceroy against the service, and prints what
// it says.
import { execFileSync, spawn } from "node:child_process";
import { join } from "node:path";

import { served } from "../../../crates/lunarlight-egress/tests/hosted/service.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "fastly_service", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*fastly_service\.wasm"/)[0]);

const service = await served();
try {
  // Viceroy runs while the service answers it, so it is waited for, not blocked on.
  const said = await new Promise((ran, failed) => {
    const config = join(crate, "tests", "viceroy.toml");
    const viceroy = spawn("viceroy", ["run", "-C", config, wasm, "--", service.url], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    let out = "";
    viceroy.stdout.on("data", (part) => (out += part));
    viceroy.on("error", failed);
    viceroy.on("close", () => ran(out));
  });
  console.log(said);
} finally {
  service.end();
}
