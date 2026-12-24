// Builds the example `conformance_component`, the application every host is held to,
// serves it in Spin, and asks it the shared suite of vectors/moth/hosts/ over HTTP;
// prints that it conforms, or each answer that was not the one its case expects.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { conform, hello, overHttp, said, started } from "../../lunarlight-moth/tests/hosts.mjs";

const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_component\.wasm"/)[0]);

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
`,
);

// Spin, told to listen on a free port, and started again on another where it
// ends before it answers.
let host;
try {
  const up = (port) =>
    (host = spawn("spin", ["up", "--listen", `127.0.0.1:${port}`], { cwd: home, stdio: ["ignore", "ignore", "inherit"] }));
  const { port, gone } = await started(up, (port) => hello(overHttp(port)));
  said(await Promise.race([conform(overHttp(port)), gone]));
} finally {
  host?.kill();
  rmSync(home, { recursive: true, force: true });
}
