// Builds the example `conformance`, the application every host is held to, serves it
// natively, and asks it the shared suite of vectors/moth/hosts/ over HTTP; prints that
// it conforms, or each answer that was not the one its case expects and each job an
// answer woke that did not run.
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { createInterface } from "node:readline";
import { join } from "node:path";

import { conform, leaving, listening, overHttp, panickedLater, said, talking, waking, wakingLeft } from "../../lunarlight-moth/tests/hosts.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync("cargo", ["build", "--locked", "--example", "conformance", "--message-format", "json"], {
  cwd: crate,
  encoding: "utf8",
  maxBuffer: 2 ** 30,
  stdio: ["ignore", "pipe", "inherit"],
});
const program = built
  .split("\n")
  .filter((line) => line.startsWith("{"))
  .map((line) => JSON.parse(line))
  .find((message) => message.reason === "compiler-artifact" && message.target?.name === "conformance")?.executable;
if (!program) throw new Error("cargo built no example `conformance`");

// The files it serves are kept in a directory of this run alone.
const files = mkdtempSync(join(tmpdir(), "lunarlight-moth-tokio-"));
const host = spawn(program, [], { stdio: ["pipe", "ignore", "pipe"] });
try {
  const gone = new Promise((_, failed) => {
    host.on("error", failed);
    host.on("exit", (code) => failed(new Error(`the process ended with ${code}`)));
  });
  host.stdin.end(`${files}\n`);
  let log = "";
  // The process says where it listens in its line `listening on …`, and each of its
  // lines is passed on to the standard error.
  const port = await Promise.race([
    new Promise((found) => {
      createInterface({ input: host.stderr }).on("line", (line) => {
        process.stderr.write(`${line}\n`);
        log += `${line}\n`;
        const at = line.match(/listening on 127\.0\.0\.1:([0-9]+)/);
        if (at) found(Number(at[1]));
      });
    }),
    gone,
  ]);
  const send = overHttp(port);
  await listening(send, gone);
  const conforming = async () => [
    ...(await conform(send, { leave: leaving(port, () => log) })),
    ...(await talking(port)),
    ...(await panickedLater(send)),
    ...(await waking(send, () => log)),
    ...(await wakingLeft(send, () => log)),
  ];
  said(await Promise.race([conforming(), gone]));
} finally {
  host.kill();
  rmSync(files, { recursive: true, force: true });
}
