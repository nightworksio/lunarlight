// Builds the example `conformance`, the application every host is held to, into a
// Compute program, serves it in Viceroy over an empty KV store, and asks it the shared
// suite of vectors/moth/hosts/ over HTTP; prints that it conforms, or each answer that
// was not the one its case expects.
import { execFileSync, spawn } from "node:child_process";
import { createServer } from "node:net";
import { join } from "node:path";

import { conform, listening, overHttp, said } from "../../../crates/lunarlight-moth/tests/hosts.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance\.wasm"/)[0]);

// A port that is free, which Viceroy is then told to listen on.
const port = await new Promise((found, failed) => {
  const probe = createServer();
  probe.on("error", failed);
  probe.listen(0, "127.0.0.1", () => {
    const { port } = probe.address();
    probe.close(() => found(port));
  });
});
const config = join(crate, "tests", "viceroy.toml");
const host = spawn("viceroy", ["serve", "-C", config, "--addr", `127.0.0.1:${port}`, wasm], {
  stdio: ["ignore", "ignore", "inherit"],
});
try {
  const gone = new Promise((_, failed) => {
    host.on("error", failed);
    host.on("exit", (code) => failed(new Error(`viceroy ended with ${code}`)));
  });
  const send = overHttp(port);
  await listening(send, gone);
  said(await Promise.race([conform(send), gone]));
} finally {
  host.kill();
}
