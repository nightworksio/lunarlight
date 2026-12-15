// Builds the example into a Compute program, serves it with Viceroy over an empty KV
// store, asks it over HTTP what a client would, and prints `it conforms`, or each answer
// that was not what the host promises and exits with a failure.
//
// What is asked: that the start ran before the first request was answered, that a
// request is routed by its path and answered as the application answers it, a `HEAD`
// with no body, that each request's id is drawn from the host's random bytes or kept
// where the client sent one, that a body is read as far as the application reads one
// whether its length is announced or not, that the KV store keeps what it is given,
// that its liveness and its readiness answer as health checks, and that doctor's
// report is answered to the operator alone.
import { execFileSync, spawn } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { createServer } from "node:net";
import { join } from "node:path";

// The key the service's bearer tokens are signed with, as its example holds it.
const tokenKey = "the operator's key of the tests, 32 bytes or more";

// A bearer token of lunarlight-token's, made as the application's keys read one:
// its parts, and an HMAC-SHA256 under `key` of them after the token's label. It is
// for `purpose`, issued `ago` seconds before now and lasting an hour.
const minted = ({ key = tokenKey, purpose = "operator", ago = 0 } = {}) => {
  const issued = Math.floor(Date.now() / 1000) - ago;
  const parts = ["llt1", "ops-1", purpose, issued, issued + 3600, randomBytes(16).toString("base64url")];
  const unsigned = `${parts.join(".")}.${Buffer.from("operator").toString("base64url")}`;
  const signature = createHmac("sha256", key).update(`lunarlight-token\n${unsigned}`).digest("base64url");
  return `${unsigned}.${signature}`;
};

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "service", "--target", "wasm32-wasip1", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*service\.wasm"/)[0]);

// A port that is free, which Viceroy is then told to listen on.
const port = await new Promise((found, failed) => {
  const probe = createServer();
  probe.on("error", failed);
  probe.listen(0, "127.0.0.1", () => {
    const { port } = probe.address();
    probe.close(() => found(port));
  });
});
const url = `http://127.0.0.1:${port}`;

const config = join(crate, "tests", "viceroy.toml");
const host = spawn("viceroy", ["serve", "-C", config, "--addr", `127.0.0.1:${port}`, wasm], {
  stdio: ["ignore", "ignore", "inherit"],
});
const failures = [];
try {
  const gone = new Promise((_, failed) => {
    host.on("error", failed);
    host.on("exit", (code) => failed(new Error(`viceroy ended with ${code}`)));
  });
  // Viceroy says it listens in words that are not the same in every version, so it is
  // asked until it answers.
  const listening = async () => {
    for (let tried = 0; tried < 300; tried++) {
      try {
        return await fetch(`${url}/started`);
      } catch {
        await new Promise((waited) => setTimeout(waited, 200));
      }
    }
    throw new Error("viceroy did not listen within a minute");
  };
  const first = await Promise.race([listening(), gone]);

  // Each answer to `request` on `path`, with its status, its headers and its body.
  const ask = async (path, request = {}) => {
    const answer = await fetch(`${url}${path}`, request);
    return { status: answer.status, headers: answer.headers, body: await answer.text() };
  };
  // Notes where what was found is not what was wanted, so that the run tells each
  // failure at its end rather than the first alone.
  const checkEqual = (what, found, wanted) => {
    if (found !== wanted) failures.push(`${what}: ${JSON.stringify(found)}, not ${JSON.stringify(wanted)}`);
  };

  // The start ran before the first request was answered.
  checkEqual("GET /started, first", `${first.status} ${await first.text()}`, "200 true");

  // Each request's id is 16 random bytes in hexadecimal, or the one the client sent.
  const drawn = await ask("/started");
  const id = drawn.headers.get("x-request-id") ?? "";
  if (!/^[0-9a-f]{32}$/.test(id)) failures.push(`a drawn request id: ${JSON.stringify(id)}`);
  const other = (await ask("/started")).headers.get("x-request-id");
  if (other === id) failures.push(`two requests were given the one id ${id}`);
  const kept = await ask("/started", { headers: { "x-request-id": "client-7" } });
  checkEqual("a request id the client sent", kept.headers.get("x-request-id"), "client-7");

  // A request is routed by its path, and a refusal answered as a problem.
  const missing = await ask("/nowhere");
  checkEqual("GET /nowhere", missing.status, 404);
  checkEqual("GET /nowhere's type", missing.headers.get("content-type"), "application/problem+json");
  const unallowed = await ask("/started", { method: "DELETE" });
  checkEqual("DELETE /started", unallowed.status, 405);
  const allowed = (unallowed.headers.get("allow") ?? "").split(", ");
  if (!allowed.includes("GET")) failures.push(`DELETE /started's Allow: ${allowed.join(", ")}`);
  const head = await ask("/started", { method: "HEAD" });
  checkEqual("HEAD /started", `${head.status} ${head.body}`, "200 ");

  // A body is read as far as the application reads one, sixteen bytes.
  const echoed = await ask("/echo", { method: "POST", body: "sixteen bytes ok" });
  checkEqual("POST /echo of 16 bytes", `${echoed.status} ${echoed.body}`, "200 sixteen bytes ok");
  const announced = await ask("/echo", { method: "POST", body: "seventeen bytes!!" });
  checkEqual("POST /echo of 17 bytes, announced", announced.status, 413);
  // A body sent in chunks announces no length, and is read to one byte past the limit.
  const chunks = new ReadableStream({
    start(controller) {
      controller.enqueue(new TextEncoder().encode("seventeen "));
      controller.enqueue(new TextEncoder().encode("bytes!!"));
      controller.close();
    },
  });
  const streamed = await ask("/echo", { method: "POST", body: chunks, duplex: "half" });
  checkEqual("POST /echo of 17 bytes, in chunks", streamed.status, 413);

  // Liveness and readiness, as a health check answers, which no cache keeps;
  // doctor's report to the operator's token alone.
  for (const path of ["/livez", "/readyz"]) {
    const answer = await ask(path);
    checkEqual(`GET ${path}`, `${answer.status} ${answer.body}`, '200 {"status":"pass"}');
    checkEqual(`GET ${path}'s type`, answer.headers.get("content-type"), "application/health+json");
    checkEqual(`GET ${path}'s caching`, answer.headers.get("cache-control"), "no-store");
  }
  const bearing = (token) => ({ headers: { authorization: `Bearer ${token}` } });
  checkEqual("GET /doctor, no token", (await ask("/doctor")).status, 401);
  for (const [what, token] of [
    ["another key", minted({ key: "another key" })],
    ["another purpose", minted({ purpose: "magic-link" })],
    ["a token past its time", minted({ ago: 7200 })],
  ]) {
    checkEqual(`GET /doctor, ${what}`, (await ask("/doctor", bearing(token))).status, 401);
  }
  const report = await ask("/doctor", bearing(minted()));
  checkEqual("GET /doctor, the operator's", report.status, 200);
  checkEqual("GET /doctor's type", report.headers.get("content-type"), "application/json");
  try {
    const checks = JSON.parse(report.body).checks.map((one) => `${one.id} ${one.status}`).join(", ");
    checkEqual("GET /doctor's checks", checks, "kv.reachable ok");
  } catch (error) {
    failures.push(`GET /doctor is no JSON: ${error}`);
  }

  // The KV store keeps a note, and a note replaced.
  checkEqual("GET /notes/greeting, none", (await ask("/notes/greeting")).status, 404);
  checkEqual("PUT /notes/greeting", (await ask("/notes/greeting", { method: "PUT", body: "hello" })).status, 204);
  const made = await ask("/notes/greeting");
  checkEqual("GET /notes/greeting, made", `${made.status} ${made.body}`, "200 hello");
  checkEqual("PUT /notes/greeting, again", (await ask("/notes/greeting", { method: "PUT", body: "hi" })).status, 204);
  const replaced = await ask("/notes/greeting");
  checkEqual("GET /notes/greeting, replaced", `${replaced.status} ${replaced.body}`, "200 hi");
} catch (error) {
  failures.push(String(error));
} finally {
  host.kill();
}

if (failures.length === 0) {
  console.log("it conforms");
} else {
  console.error(failures.join("\n"));
  process.exitCode = 1;
}
