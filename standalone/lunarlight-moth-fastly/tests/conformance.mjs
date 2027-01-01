// Builds the example `conformance`, the application every host is held to, into a
// Compute program, serves it in Viceroy over an empty KV store, and asks it the shared
// suite of vectors/moth/hosts/ over HTTP; prints that it conforms, or each answer that
// was not the one its case expects. Its files are kept in a stand-in for S3 of this
// script's own, which holds each request the service sends to its signature.
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { s3 } from "../../../crates/lunarlight-files-s3/tests/s3.mjs";
import { checked } from "../../../crates/lunarlight-files-s3/tests/stand_in.mjs";
import { conform, heard, hello, overHttp, panicked, said, started } from "../../../crates/lunarlight-moth/tests/hosts.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance\.wasm"/)[0]);

// What Viceroy is told, with where the bucket is, which a service reads from a config
// store as it has no environment of its own.
const bucket = await s3();
const home = mkdtempSync(join(tmpdir(), "lunarlight-moth-fastly-"));
const config = join(home, "viceroy.toml");
writeFileSync(
  config,
  `${readFileSync(join(crate, "tests", "viceroy.toml"), "utf8")}
[local_server.config_stores.conformance]
format = "inline-toml"
[local_server.config_stores.conformance.contents]
s3 = ${JSON.stringify(bucket.url)}
`,
);

// The shared suite, and after it a panic, which ends its run.
const asked = async (port, held) => {
  const send = overHttp(port);
  return [...(await conform(send, held)), ...(await panicked(send, log))];
};

// Viceroy, told to listen on a free port, and started again on another where it
// ends before it answers.
let host;
let log;
try {
  const serve = (port) => {
    host = spawn("viceroy", ["serve", "-C", config, "--addr", `127.0.0.1:${port}`, wasm], { cwd: crate, stdio: ["ignore", "pipe", "pipe"] });
    log = heard(host);
    return host;
  };
  const { port, gone } = await started(serve, (port) => hello(overHttp(port)));
  // The stand-in is held to what S3 refuses before the host is held to it.
  const failures = await checked();
  // A write waits for its client in Viceroy, as in Fastly's own host, and the service
  // is told nothing meanwhile: the platform ends it, by the longest a request may run.
  said([...failures, ...(await Promise.race([asked(port, { unwinds: false, holds: false, leave: false }), gone]))]);
} finally {
  host?.kill();
  bucket.end();
  rmSync(home, { recursive: true, force: true });
}
