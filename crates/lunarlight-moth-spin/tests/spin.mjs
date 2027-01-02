// Builds the example application into a component, serves it with two instances
// of Spin at once over one database in the directory it is given, and prints that
// it conforms, or what went wrong.
//
// Each instance runs the component from Spin's HTTP trigger and from its cron
// trigger, which ticks each second. The application answers a request as Moth
// does, refuses a body past its limit or its time, consumes from its queue at a tick what a
// request sent to it, and runs its job of each minute once a minute, however many
// instances tick. Its webhooks are sent by a job of each minute as well: one leaves
// for the internet, and one addressed inside the network is never asked of Spin,
// though the manifest lets the component reach it. It answers its liveness and its readiness as health checks, and
// doctor's report to a bearer token of the operator's alone, whose key it never
// prints. Work a request leaves is done after its answer, and the component says so
// where it is cut. It shows its host by its configuration, and nothing of the database's
// address. With `postgres` after the directory, the database is the Postgres
// server at the address `LUNARLIGHT_TEST_POSTGRES` holds, which the component is
// given as its `DATABASE_URL`; otherwise it is named Spin's own SQLite,
// `sqlite:default`, which both instances open in the one directory.
import { execFileSync, spawn } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { copyFileSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { request as asked } from "node:http";
import { join } from "node:path";

import { ANSWERED, bounded, started } from "../../lunarlight-moth/tests/hosts.mjs";

const MODE = process.argv[3] ?? "";

// The key the component's bearer tokens are signed with, its variable token_key, a secret.
const tokenKey = "the operator's key of the tests, 32 bytes or more";

// A bearer token of lunarlight-token's, made as the application's keys read one:
// a JWT whose type is its purpose, signed with HMAC-SHA256 under `key`. It is for
// `purpose`, issued `ago` seconds before now and lasting an hour.
const minted = ({ key = tokenKey, purpose = "operator", ago = 0 } = {}) => {
  const iat = Math.floor(Date.now() / 1000) - ago;
  const written = (part) => Buffer.from(JSON.stringify(part)).toString("base64url");
  const header = written({ alg: "HS256", typ: `${purpose}+jwt`, kid: "ops-1" });
  const claims = written({ sub: "operator", exp: iat + 3600, iat, jti: randomBytes(16).toString("base64url") });
  const signature = createHmac("sha256", key).update(`${header}.${claims}`).digest("base64url");
  return `${header}.${claims}.${signature}`;
};

// Where the manifest lets the component send its webhooks: a name that nobody has,
// and an address inside, so that it is the application that keeps from it.
const hooked = ["https://hooked.out-there", "https://10.0.0.5"];

// What the manifest gives the component of its database: the address, and for the
// Postgres server leave to reach it at its host and port, 5432 unless the address
// says another.
let server = `allowed_outbound_hosts = ${JSON.stringify(hooked)}
environment = { DATABASE_URL = "sqlite:default" }
`;
if (MODE === "postgres") {
  const address = process.env.LUNARLIGHT_TEST_POSTGRES;
  if (!address) throw new Error("LUNARLIGHT_TEST_POSTGRES is not set");
  const { hostname, port } = new URL(address);
  server = `allowed_outbound_hosts = ${JSON.stringify([...hooked, `postgres://${hostname}:${port || 5432}`])}
environment = { DATABASE_URL = ${JSON.stringify(address)} }
`;
}

const built = execFileSync(
  "cargo",
  ["build", "--example", "moth_spin_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*moth_spin_component\.wasm"/)[0]);

// The one component, as each trigger runs it.
const component = (name) => `[component.${name}]
source = "app.wasm"
sqlite_databases = ["default"]
key_value_stores = ["default"]
${server}
[component.${name}.variables]
token_key = "{{ token_key }}"
`;

// Spin keeps the database `default` in `.spin` beside the manifest, so an
// application in a directory of its own starts with an empty one, which both
// instances share.
const home = mkdtempSync(join(process.argv[2], "spin-"));
copyFileSync(wasm, join(home, "app.wasm"));
writeFileSync(
  join(home, "spin.toml"),
  `spin_manifest_version = 2

[application]
name = "lunarlight-moth-spin-app"
version = "0.0.0"

[variables]
token_key = { required = true, secret = true }

[[trigger.http]]
route = "/..."
component = "web"

[[trigger.cron]]
component = "tick"
cron_expression = "* * * * * *"

${component("web")}
${component("tick")}`,
);

const waited = (ms) => new Promise((done) => setTimeout(done, ms));

// Each instance of Spin that was started, the ones that ended among them.
const hosts = [];
try {
  // An instance of Spin, told to listen on a free port and asked until it
  // answers: Spin does not say when it listens in a way that is the same in every
  // version. One that ends before it answers is started again on another port,
  // by itself: the other instance is not started again with it.
  const instance = () =>
    started(
      (port) => {
        const up = ["up", "--listen", `127.0.0.1:${port}`];
        // Where Spin reads a variable no other provider keeps.
        const env = { ...process.env, SPIN_VARIABLE_TOKEN_KEY: tokenKey };
        const host = spawn("spin", up, { cwd: home, env, stdio: ["ignore", "ignore", "inherit"] });
        hosts.push(host);
        return host;
      },
      async (port) => (await fetch(`http://127.0.0.1:${port}/hello`, { signal: AbortSignal.timeout(ANSWERED) })).text(),
    );
  // The one after the other, so that a start that fails leaves none starting.
  const instances = [await instance(), await instance()];
  // Rejects when either ends; a check that does not wait on it is not ended by it.
  const gone = Promise.race(instances.map((one) => one.gone));
  gone.catch(() => {});
  const url = `http://127.0.0.1:${instances[0].port}`;
  const ask = (path, init) => fetch(`${url}${path}`, { ...init, signal: AbortSignal.timeout(ANSWERED) });
  const mark = async (name) => (await ask(`/marks/${name}`)).text();
  const race = (work) => Promise.race([work, gone]);

  const failures = [];
  // Notes where what was got is not what was wanted, so that the run tells each
  // failure at its end rather than the first alone.
  const checkEqual = (what, got, wanted) => {
    if (got !== wanted) failures.push(`${what}: ${JSON.stringify(got)}, not ${JSON.stringify(wanted)}`);
  };

  // A request is answered by the application.
  const hello = await ask("/hello");
  checkEqual("the greeting's status", hello.status, 200);
  checkEqual("the greeting", await hello.text(), "hello");
  const head = await ask("/hello", { method: "HEAD" });
  checkEqual("the status of a HEAD of the greeting", head.status, 200);
  checkEqual("the body of a HEAD of the greeting", await head.text(), "");
  const echo = await ask("/echo", { method: "POST", body: "ping" });
  checkEqual("the echo's status", echo.status, 200);
  checkEqual("the echo", await echo.text(), "ping");
  const over = await ask("/echo", { method: "POST", body: "x".repeat(2048) });
  checkEqual("the status of a body past the limit", over.status, 413);
  // A client that sends no more holds the component no longer than the application
  // lets a body take, and neither does one that sends a byte ten times a second.
  const slow = (again) =>
    new Promise((answered, failed) => {
      let sending;
      const sent = asked(`${url}/echo`, { method: "POST", agent: false, headers: { "content-length": 1000 } }, (answer) => {
        clearInterval(sending);
        answered(answer.statusCode);
        answer.resume();
        sent.destroy();
      });
      sent.on("error", (error) => {
        clearInterval(sending);
        failed(error);
      });
      sent.write("p");
      if (again) sending = setInterval(() => sent.write("p"), 100);
      setTimeout(() => {
        clearInterval(sending);
        answered("no answer");
        sent.destroy();
      }, 30_000).unref();
    });
  checkEqual("the status of a body that stops", await race(slow(false)), 408);
  checkEqual("the status of a body that trickles", await race(slow(true)), 408);
  checkEqual("the status of a path of no route", (await ask("/nowhere")).status, 404);

  // Each line of the application's is an object of JSON on a line of its own of
  // what Spin keeps of the component's standard error, timed by the host.
  const logs = join(home, ".spin", "logs");
  const errors = readdirSync(logs).filter((name) => name.includes("stderr"));
  const logged = errors.flatMap((name) => readFileSync(join(logs, name), "utf8").split("\n"));
  const greeted = logged.find((line) => line.includes("GET /hello answered 200")) ?? "{}";
  checkEqual("the level of a line of the log", JSON.parse(greeted).level, "INFO");
  checkEqual("whether a line of the log is timed", typeof JSON.parse(greeted).timestamp, "string");

  // A client that reads nothing of an answer holds the component no longer than the
  // application lets one take: the component says so while the client still waits.
  const written = (line) =>
    readdirSync(logs)
      .filter((name) => name.includes("stderr"))
      .some((name) => readFileSync(join(logs, name), "utf8").includes(line));
  const late = () => written("its client did not take it in time");
  const unread = await new Promise((answered, failed) => {
    const reading = asked(`${url}/long`, { agent: false }, (answer) => {
      clearTimeout(headless);
      answered(answer);
    });
    const headless = bounded(reading, failed);
    reading.on("error", failed);
    reading.end();
  });
  unread.on("error", () => {});
  for (let tried = 0; tried < 60 && !late(); tried++) await race(waited(500));
  checkEqual("whether an answer nobody reads is given up on", late(), true);
  unread.destroy();
  // One that is read is sent whole.
  const taken = await (await ask("/long")).text();
  checkEqual("the length of an answer that is read", taken.length, 16 * 1024 * 1024);

  // How the host shows itself: its configuration, and nothing of the
  // database's address.
  const backend =
    MODE === "postgres" ? "Postgres { address: [REDACTED:DATABASE_URL], roots: None }" : 'Sqlite { label: "default", busy: 5s }';
  checkEqual(
    "how the host shows itself",
    await (await ask("/shown")).text(),
    `Host { config: Config { backend: ${backend}, polling: Polling { claims: Claims { visibility: 300s, remembered: 86400s, batch: 10 }, rounds: 5 } }, .. }`,
  );

  // Liveness and readiness, as a health check answers, which no cache keeps;
  // doctor's report to a bearer token of the operator's alone.
  for (const path of ["/livez", "/readyz"]) {
    const answer = await ask(path);
    checkEqual(`${path}'s status`, answer.status, 200);
    checkEqual(`${path}'s type`, answer.headers.get("content-type"), "application/health+json");
    checkEqual(`${path}'s caching`, answer.headers.get("cache-control"), "no-store");
    checkEqual(`${path}'s body`, await answer.text(), '{"status":"pass"}');
  }
  const bearing = (token) => ({ headers: { authorization: `Bearer ${token}` } });
  checkEqual("doctor's report without a token", (await ask("/doctor")).status, 401);
  for (const [what, token] of [
    ["another key", minted({ key: "another key" })],
    ["another purpose", minted({ purpose: "magic-link" })],
    ["a token past its time", minted({ ago: 7200 })],
  ]) {
    checkEqual(`doctor's report to ${what}`, (await ask("/doctor", bearing(token))).status, 401);
  }
  const report = await ask("/doctor", bearing(minted()));
  checkEqual("doctor's report's status", report.status, 200);
  checkEqual("doctor's report's type", report.headers.get("content-type"), "application/json");
  const read = await report.text();
  if (read.includes(tokenKey)) failures.push(`doctor's report prints the token's key: ${read}`);
  try {
    const checks = JSON.parse(read).checks.map((one) => `${one.id} ${one.status}`).join(", ");
    checkEqual("doctor's report's checks", checks, "database.reachable ok");
  } catch (error) {
    failures.push(`doctor's report is no JSON: ${error}`);
  }

  // A message sent is consumed at a tick. Its name is the run's own, so that a
  // server that holds the marks of an earlier run still says what this one did.
  const name = `sent-${Date.now()}`;
  const queues = { queue: name, "kv-queue": `kv-${name}` };
  for (const [queue, sent] of Object.entries(queues)) {
    checkEqual(`the status of a message sent to ${queue}`, (await ask(`/${queue}/${sent}`, { method: "POST" })).status, 202);
  }
  for (const [queue, sent] of Object.entries(queues)) {
    let consumed = "0";
    for (let tried = 0; tried < 60 && consumed === "0"; tried++) {
      await race(waited(500));
      consumed = await mark(sent);
    }
    checkEqual(`the mark of the message of ${queue}, after it was consumed`, consumed, "1");
  }

  // Work a request left is done after its answer, and where it then waits for what
  // never comes, the component says that it was cut.
  const after = `after-${name}`;
  checkEqual("the status of a request that leaves work", (await ask(`/after/${after}`, { method: "POST" })).status, 202);
  const cut = () => written("the work after an answer was cut: it waited for something that nothing here wakes");
  for (let tried = 0; tried < 60 && !cut(); tried++) await race(waited(500));
  checkEqual("whether work that was cut is told of", cut(), true);
  checkEqual("the mark of the work done after an answer", await mark(after), "1");

  // A webhook is written for two subscribers of this run's own, and waits for its
  // job, which fires while the marks of the job below are waited for.
  checkEqual("the status of a webhook written", (await ask(`/hooks/${name}`, { method: "POST" })).status, 202);

  // The job of each minute adds one to its mark once each minute, however many
  // instances tick: the mark rises one at a time, a minute apart.
  const first = Number(await mark("job"));
  const seen = [first];
  const deadline = Date.now() + 150_000;
  while (seen.at(-1) < first + 2 && Date.now() < deadline) {
    await race(waited(500));
    const now = Number(await mark("job"));
    if (now !== seen.at(-1)) seen.push(now);
  }
  const rose = seen.map((count) => count - first);
  if (rose.join() !== "0,1,2") failures.push(`the job's mark rose ${rose.join(", ")}, and not one a minute`);

  // The one that leads inside is given up on unsent. The other is tried, finds no
  // host of its name, and is to be tried again.
  const told = async () => (await ask(`/hooks/${name}`)).text();
  let hooks = await told();
  for (let tried = 0; tried < 120 && hooks.split("\n").length < 2; tried++) {
    await race(waited(500));
    hooks = await told();
  }
  checkEqual(
    "what came of each webhook",
    hooks,
    `in-${name} given_up: it was not answered: refused\nout-${name} again: it was not answered: unconnected`,
  );

  console.log(failures.length === 0 ? "it conforms" : failures.join("\n"));
} finally {
  for (const host of hosts) host.kill();
  rmSync(home, { recursive: true, force: true });
}
