// Builds the example `conformance`, the application every host is held to, serves it
// as a Function app's custom handler, and asks it the shared suite of
// vectors/moth/hosts/ over HTTP, as the Functions host forwards a client's request;
// prints that it conforms, or each answer that was not the one its case expects and
// each job an answer woke that did not run.
//
// The Functions host hands a request over whole and sends its answer whole, so the
// handler starts no application that streams and is asked nothing it would leave; its
// application is given no files.
import { execFileSync, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { join } from "node:path";

import { conform, listening, overHttp, panickedLater, said, waking, wakingLeft } from "../../lunarlight-moth/tests/hosts.mjs";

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

const handler = spawn(program, [], { stdio: ["ignore", "ignore", "pipe"] });
try {
  const gone = new Promise((_, failed) => {
    handler.on("error", failed);
    handler.on("exit", (code) => failed(new Error(`the process ended with ${code}`)));
  });
  // The process says where it listens in its line `listening on …`, and each of its
  // lines is passed on to the standard error.
  let log = "";
  const port = await Promise.race([
    new Promise((found) => {
      createInterface({ input: handler.stderr }).on("line", (line) => {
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
    ...(await conform(send, { streams: false, holds: false, files: false, leave: false })),
    ...(await panickedLater(send)),
    ...(await waking(send, () => log)),
    ...(await wakingLeft(send, () => log)),
  ];
  said(await Promise.race([conforming(), gone]));
} finally {
  handler.kill();
}
