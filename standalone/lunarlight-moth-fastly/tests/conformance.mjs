// Builds the example `conformance`, the application every host is held to, into a
// Compute program, serves it in Viceroy over an empty KV store, and asks it the shared
// suite of vectors/moth/hosts/ over HTTP; prints that it conforms, or each answer that
// was not the one its case expects.
import { execFileSync, spawn } from "node:child_process";
import { join } from "node:path";

import { conform, heard, hello, overHttp, panicked, said, started } from "../../../crates/lunarlight-moth/tests/hosts.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance\.wasm"/)[0]);

// The shared suite, and after it a panic, which ends its run.
const asked = async (port, held) => {
  const send = overHttp(port);
  return [...(await conform(send, held)), ...(await panicked(send, log))];
};

// Viceroy, told to listen on a free port, and started again on another where it
// ends before it answers.
const config = join(crate, "tests", "viceroy.toml");
let host;
let log;
try {
  const serve = (port) => {
    host = spawn("viceroy", ["serve", "-C", config, "--addr", `127.0.0.1:${port}`, wasm], { stdio: ["ignore", "pipe", "pipe"] });
    log = heard(host);
    return host;
  };
  const { port, gone } = await started(serve, (port) => hello(overHttp(port)));
  said(await Promise.race([asked(port, { unwinds: false, files: false }), gone]));
} finally {
  host?.kill();
}
