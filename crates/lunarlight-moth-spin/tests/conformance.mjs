// Builds the example `conformance_component`, the application every host is held to,
// serves it in Spin, and asks it the shared suite of vectors/moth/hosts/ over HTTP;
// prints that it conforms, or each answer that was not the one its case expects. Its
// files are kept in a stand-in for S3 of this script's own, which holds each request
// Spin sends to its signature.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { REGION, s3 } from "../../lunarlight-files-s3/tests/s3.mjs";
import { checked } from "../../lunarlight-files-s3/tests/stand_in.mjs";
import { conform, hello, leaving, overHttp, panicked, said, started } from "../../lunarlight-moth/tests/hosts.mjs";

const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_component\.wasm"/)[0]);

const bucket = await s3();

// The application in a directory of its own, whose key-value store starts empty.
const home = mkdtempSync(join(process.argv[2], "spin-conformance-"));
copyFileSync(wasm, join(home, "app.wasm"));
writeFileSync(
  join(home, "spin.toml"),
  `spin_manifest_version = 2

[application]
name = "lunarlight-moth-spin-conformance"
version = "0.0.0"

[[trigger.http]]
route = "/..."
component = "web"

[component.web]
source = "app.wasm"
key_value_stores = ["default"]
allowed_outbound_hosts = [${JSON.stringify(bucket.url)}]
environment = { AWS_REGION = "${REGION}", AWS_ENDPOINT_URL_S3 = ${JSON.stringify(bucket.url)} }
`,
);

// What the component has written to its standard error, which Spin keeps in a file.
const logs = join(home, ".spin", "logs");
const log = () =>
  (existsSync(logs) ? readdirSync(logs) : [])
    .filter((name) => name.includes("stderr"))
    .map((name) => readFileSync(join(logs, name), "utf8"))
    .join("");

// The shared suite, and after it a panic, which ends its instance.
const asked = async (port, held) => {
  const send = overHttp(port);
  return [...(await conform(send, held)), ...(await panicked(send, log))];
};

// Spin, told to listen on a free port, and started again on another where it
// ends before it answers.
let host;
try {
  const up = (port) =>
    (host = spawn("spin", ["up", "--listen", `127.0.0.1:${port}`], { cwd: home, stdio: ["ignore", "ignore", "inherit"] }));
  const { port, gone } = await started(up, (port) => hello(overHttp(port)));
  // The stand-in is held to what S3 refuses before the host is held to it.
  const failures = await checked();
  said([...failures, ...(await Promise.race([asked(port, { unwinds: false, holds: false, leave: leaving(port, log) }), gone]))]);
} finally {
  host?.kill();
  bucket.end();
  rmSync(home, { recursive: true, force: true });
}
