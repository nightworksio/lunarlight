// Builds the example `conformance_wasi`, the application every host is held to,
// serves it with `wasmtime serve`, and asks it the shared suite of vectors/moth/hosts/
// over HTTP; prints that it conforms, or each answer that was not the one its case
// expects. Its files are kept in a stand-in for S3 of this script's own, which holds
// each request the component sends to its signature.
//
// `wasmtime serve` names no client, so the suite is asked as of a host told none, and
// gives the component nothing of a platform's own: one that imported anything more
// than `wasi:http` and `wasi:cli` would not be served.
import { execFileSync, spawn } from "node:child_process";
import { join } from "node:path";

import { REGION, s3 } from "../../lunarlight-files-s3/tests/s3.mjs";
import { checked } from "../../lunarlight-files-s3/tests/stand_in.mjs";
import { conform, heard, hello, leaving, overHttp, panicked, said, started } from "../../lunarlight-moth/tests/hosts.mjs";

const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_wasi", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_wasi\.wasm"/)[0]);

const bucket = await s3();

// What the component has written to its standard error, which wasmtime passes on.
let log = () => "";

// Work a request left for after its answer, which waits for what never comes: the
// answer is sent, and the component then says that the work was cut.
const CUT = "the work after an answer was cut: it waited for something that nothing here wakes";
const lingered = async (send) => {
  const before = log().length;
  const { status } = await send({ method: "POST", path: "/after", headers: [["host", "localhost"]], body: "" });
  const cut = () => log().slice(before).includes(CUT);
  for (let tried = 0; tried < 50 && !cut(); tried++) await new Promise((waited) => setTimeout(waited, 100));
  const failures = [];
  if (status !== 202) failures.push(`a request that leaves work was answered ${status}, not 202`);
  if (!cut()) failures.push(`work after an answer that waits is not told of as cut: ${log().slice(before)}`);
  return failures;
};

// The shared suite, the work after an answer, and after them a panic, which ends its
// instance.
const asked = async (port) => {
  const send = overHttp(port);
  const held = { unwinds: false, clients: false, leave: leaving(port, () => log()) };
  return [...(await conform(send, held)), ...(await lingered(send)), ...(await panicked(send, () => log()))];
};

// wasmtime, told to listen on a free port, and started again on another where it ends
// before it answers. The on-demand allocator, since the pooling one `serve` takes by
// default maps its pool of stacks, some 2 GiB, before any request, which a bound of
// the memory a test may write refuses (.github/scripts/bounded.sh).
let host;
try {
  const up = (port) => {
    host = spawn(
      "wasmtime",
      [
        "serve",
        "-Scli",
        "-Opooling-allocator=n",
        "--addr",
        `127.0.0.1:${port}`,
        "--env",
        `AWS_REGION=${REGION}`,
        "--env",
        `AWS_ENDPOINT_URL_S3=${bucket.url}`,
        wasm,
      ],
      { stdio: ["ignore", "pipe", "pipe"] },
    );
    log = heard(host);
    return host;
  };
  const { port, gone } = await started(up, (port) => hello(overHttp(port)));
  // The stand-in is held to what S3 refuses before the host is held to it.
  const failures = await checked();
  said([...failures, ...(await Promise.race([asked(port), gone]))]);
} finally {
  host?.kill();
  bucket.end();
}
