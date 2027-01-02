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
import { conform, freePort, heard, hello, leaving, overHttp, panicked, said, started } from "../../lunarlight-moth/tests/hosts.mjs";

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

// A job that an answer wakes, which a host that waits for no instant runs at none: the
// component says so.
const UNWOKEN = "the job `tick` was to be woken, and is not: its host waits for no instant";
const unwoken = async (send) => {
  const before = log().length;
  const { status, body } = await send({ method: "POST", path: "/wake", headers: [["host", "localhost"]], body: "" });
  const told = () => log().slice(before).includes(UNWOKEN);
  for (let tried = 0; tried < 50 && !told(); tried++) await new Promise((waited) => setTimeout(waited, 100));
  const failures = [];
  if (status !== 200 || body !== "woken") failures.push(`a request that wakes a job: ${status} ${body}`);
  if (!told()) failures.push(`a job that is not woken is not told of: ${log().slice(before)}`);
  return failures;
};

// The region the component's environment holds, as wasmtime was told it.
const environed = async (send) => {
  const { status, body } = await send({ method: "GET", path: "/environment", headers: [["host", "localhost"]], body: "" });
  return status === 200 && body === REGION ? [] : [`the environment handed over: ${status} ${body}`];
};

// The shared suite, the work after an answer, a job one wakes, the environment, and
// after them a panic, which ends its instance.
const asked = async (port) => {
  const send = overHttp(port);
  const held = { unwinds: false, holds: false, clients: false, leave: leaving(port, () => log()) };
  const conforms = await conform(send, held);
  return [
    ...conforms,
    ...(await lingered(send)),
    ...(await unwoken(send)),
    ...(await environed(send)),
    ...(await panicked(send, () => log())),
  ];
};

// A component whose build panics before the application starts: its panic is a line
// of the log, written through the rules that ship, with no password that it quotes.
const beforeStart = async () => {
  const port = await freePort();
  const args = ["serve", "-Scli", "-Opooling-allocator=n", "--addr", `127.0.0.1:${port}`];
  const panicking = spawn("wasmtime", [...args, "--env", "CONFORMANCE_BUILD=panics", wasm], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  const told = heard(panicking);
  try {
    const send = overHttp(port);
    const request = { method: "GET", path: "/", headers: [["host", "localhost"]], body: "" };
    for (let tried = 0; tried < 50 && !told().includes("a panic at "); tried++) {
      await send(request).catch(() => undefined);
      await new Promise((waited) => setTimeout(waited, 100));
    }
    const failures = [];
    if (!told().includes("a panic at ")) failures.push(`a panic before the start is no line of the log: ${told()}`);
    if (told().includes("hunter2")) failures.push("the log holds the password a panic before the start quotes");
    return failures;
  } finally {
    panicking.kill();
  }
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
  const served = await Promise.race([asked(port), gone]);
  said([...failures, ...served, ...(await beforeStart())]);
} finally {
  host?.kill();
  bucket.end();
}
