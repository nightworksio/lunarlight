// Builds the example application into a Worker, with this crate's worker.js as
// its main module, runs it inside workerd, and prints what failed of it, or
// that it conforms: its requests, the files port over R2, its job fired by a
// cron trigger, its queue's messages done, tried again and set aside, a
// workflow whose steps Cloudflare's Workflows record, a stream of events and a
// WebSocket held in the isolate, the same stream answered in its Durable
// Object, the SQL of the object, and a room of sockets and streams the object
// holds, each guarded as any request; and its health: liveness, readiness
// over D1, and doctor's report to an operator alone.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, which is where
// `npm install miniflare` ran. The wasm-bindgen on the PATH must be the version in
// Cargo.lock, and says so where it is not.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--example", "moth_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*moth_worker\.wasm"/)[0];

// What failed, each in a line of its own.
const failed = [];
const check = (what, held) => {
  if (!held) failed.push(what);
};

// What `promise` comes to, or `undefined` where it takes longer than five
// seconds.
const within = (promise) => Promise.race([promise, sleep(5000).then(() => undefined)]);

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "app", JSON.parse(wasm)]);
  // The JavaScript a crate writes inline, such as the worker crate's own
  // start, is a module of its own under snippets/, which app.js imports.
  const snippets = existsSync(join(out, "snippets"))
    ? readdirSync(join(out, "snippets"), { recursive: true })
        .filter((path) => path.endsWith(".js"))
        .map((path) => join("snippets", path))
    : [];
  // The port the Worker is served at, which the application listens at,
  // so that a request's Host names where it was sent: one the machine
  // hands out, taken back before Miniflare listens on it.
  const port = await new Promise((resolve) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
  const worker = new Miniflare({
    host: "127.0.0.1",
    port,
    bindings: { PORT: String(port), OPERATOR_KEY: "operator-key" },
    modules: [
      { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
      { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
      { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
      ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
    ],
    d1Databases: ["DB"],
    r2Buckets: ["FILES"],
    durableObjects: { HELD: { className: "Held", useSQLite: true } },
    workflows: { FLOWS: { name: "flows", className: "Flow" } },
    queueProducers: { WORK: { queueName: "work" }, DEAD: { queueName: "dead" } },
    queueConsumers: { work: { maxBatchTimeout: 1, maxRetries: 5 }, dead: { maxBatchTimeout: 1 } },
    compatibilityDate: "2026-07-01",
    unsafeTriggerHandlers: true,
    cf: false,
    // What the Worker writes to its console goes to the standard error, so
    // that the standard output holds what this script says alone.
    handleRuntimeStdio(stdout, stderr) {
      stdout.pipe(process.stderr);
      stderr.pipe(process.stderr);
    },
    handleStructuredLogs({ level, message }) {
      process.stderr.write(`${level} ${message}\n`);
    },
  });
  const ask = (path, init) => worker.dispatchFetch(`http://127.0.0.1:${port}${path}`, init);
  try {
    // A request, answered by the application, which the first event started.
    let answer = await ask("/hello");
    check("a request is answered by the application", answer.status === 200 && (await answer.text()) === "hello from a Worker");
    check("a request is answered with its id", answer.headers.has("x-request-id"));

    // Liveness and readiness, as a health check answers, which no cache
    // keeps; doctor's report to the operator's key alone, which it never
    // prints.
    const health = async (path, init) => {
      const answered = await ask(path, init);
      const type = answered.headers.get("content-type");
      return { status: answered.status, type, cached: answered.headers.get("cache-control"), body: await answered.text() };
    };
    const pass = { status: 200, type: "application/health+json", cached: "no-store", body: '{"status":"pass"}' };
    for (const path of ["/livez", "/readyz"]) {
      const answered = await health(path);
      check(`${path} answers that it passes, not ${JSON.stringify(answered)}`, JSON.stringify(answered) === JSON.stringify(pass));
    }
    for (const authorization of [undefined, "Bearer another-key", "Basic b3BlcmF0b3Ita2V5"]) {
      const headers = authorization === undefined ? {} : { Authorization: authorization };
      const refused = await health("/doctor", { headers });
      check(`doctor's report is refused 401 to ${authorization}, not ${refused.status}`, refused.status === 401);
    }
    const report = await health("/doctor", { headers: { Authorization: "Bearer operator-key" } });
    check(`doctor's report is answered to the operator, not ${report.status}`, report.status === 200 && report.type === "application/json");
    check("doctor's report is kept by no cache", report.cached === "no-store");
    check(`doctor's report never prints the operator's key: ${report.body}`, !report.body.includes("operator-key"));
    try {
      const read = JSON.parse(report.body);
      const checks = read.checks.map((one) => `${one.id} ${one.status}`).join(", ");
      check(`doctor's report holds every check, not ${checks}`, read.status === "ok" && checks === "d1.reachable ok, operator.key ok");
    } catch (error) {
      check(`doctor's report is JSON: ${error}`, false);
    }

    // The suite of the files port, over the R2 bucket bound as FILES.
    answer = await ask("/files");
    check("the files port passes its suite over R2", (await answer.text()) === "it conforms");

    // D1, whose table the start made, and the application's body limit.
    answer = await ask("/notes", { method: "POST", body: "milk" });
    check("a note is written to D1", answer.status === 201);
    await answer.arrayBuffer();
    answer = await ask("/notes");
    check("the notes are read back from D1, in the table the start made", (await answer.text()) === "milk");
    answer = await ask("/notes", { method: "POST", body: "x".repeat(17) });
    check("a body past the application's limit is refused 413", answer.status === 413);
    await answer.arrayBuffer();

    // A cron trigger of every minute, which runs the job of every five.
    const due = Date.UTC(2027, 0, 15, 8, 5);
    for (const time of [due, due + 60_000]) {
      answer = await ask(`/cdn-cgi/handler/scheduled?cron=${encodeURIComponent("* * * * *")}&time=${time}`);
      check(`the firing at ${time} runs`, (await answer.text()) === "ok");
    }
    answer = await ask("/fired");
    check("the job due at a firing ran once, for the instant it was due at", (await answer.text()) === `tick ${due}`);

    // A queue: a message done, one tried again after the wait its handler
    // named, and one set aside, whose letter the dead-letter queue takes.
    for (const word of ["done", "again", "never"]) {
      answer = await ask(`/queue/${word}`, { method: "POST" });
      check(`the message ${word} is sent`, answer.status === 202);
      await answer.arrayBuffer();
    }
    let queued = "";
    for (let tries = 0; tries < 60 && queued !== "again:2,dead:never,done:1"; tries += 1) {
      await sleep(500);
      queued = await (await ask("/queued")).text();
    }
    check(`the messages are done, tried again and set aside, not ${JSON.stringify(queued)}`, queued === "again:2,dead:never,done:1");

    // A workflow: an order whose charge is busy at its first try and done at
    // its second, a second later, and which cools off a second before it is
    // shipped; one whose charge is refused for good; and the first started
    // again under its id, once the platform holds it.
    const order = async (id, word, status) => {
      answer = await ask(`/flows/${id}`, { method: "POST", body: word });
      check(`the order ${id} of ${word} is answered ${status}, not ${answer.status}`, answer.status === status);
      await answer.arrayBuffer();
    };
    await order("o-1", "milk", 201);
    await order("o-2", "never", 201);
    const settled = async (id) => {
      let status = "";
      for (let tries = 0; tries < 60 && status !== "done" && status !== "failed"; tries += 1) {
        await sleep(500);
        status = await (await ask(`/flows/${id}`)).text();
      }
      return status;
    };
    const done = await settled("o-1");
    check(`the order comes to its end, not ${JSON.stringify(done)}`, done === "done");
    const refused = await settled("o-2");
    check(`the order whose charge is refused fails, not ${JSON.stringify(refused)}`, refused === "failed");
    await order("o-1", "eggs", 200);
    answer = await ask("/flowed");
    check("the order was shipped once, its charge done at its second try, of its first word", (await answer.text()) === "milk:2");
    answer = await ask("/flows/o-3");
    check("an order never started is not found", answer.status === 404);
    await answer.arrayBuffer();

    // Connections held in the isolate: a stream of events, which goes on
    // after the last event its client read, and a socket that echoes. The
    // same stream is answered alike in a Durable Object.
    for (const [path, where] of [
      ["/ticks", "in the isolate"],
      ["/rooms/lobby/ticks", "in a Durable Object"],
    ]) {
      answer = await ask(path, { headers: { "Last-Event-ID": "4" } });
      check(`a stream of events is answered as one ${where}`, answer.headers.get("content-type") === "text/event-stream");
      const ticks = await within(answer.text());
      check(
        `a stream ${where} writes its events after the last one read, not ${JSON.stringify(ticks)}`,
        ticks === "id: 5\ndata: tick 5\n\nid: 6\ndata: tick 6\n\nid: 7\ndata: tick 7\n\n",
      );
    }
    const handshake = {
      Upgrade: "websocket",
      Connection: "Upgrade",
      "Sec-WebSocket-Key": "dGhlIHNhbXBsZSBub25jZQ==",
      "Sec-WebSocket-Version": "13",
    };
    const upgraded = await ask("/echo", { headers: handshake });
    check(`a socket is upgraded to in the isolate, not ${upgraded.status}`, upgraded.status === 101 && upgraded.webSocket);
    if (upgraded.webSocket) {
      const echo = upgraded.webSocket;
      echo.accept();
      const echoed = new Promise((resolve) => echo.addEventListener("message", (event) => resolve(event.data), { once: true }));
      echo.send("hello");
      check("a socket in the isolate echoes what it is sent", (await within(echoed)) === "hello");
      echo.close(1000, "done");
    }
    answer = await ask("/echo", { headers: { ...handshake, Origin: "https://evil.example" } });
    check(`a socket opened from a page of another site is refused 403, not ${answer.status}`, answer.status === 403);
    await answer.arrayBuffer();
    answer = await ask("/echo");
    check(`a socket asked for with no handshake is refused 426, not ${answer.status}`, answer.status === 426);
    await answer.arrayBuffer();

    // The SQL of a Durable Object, from the Worker.
    answer = await ask("/kept/plum", { method: "POST" });
    check("a word is written to the Durable Object's database", answer.status === 201);
    await answer.arrayBuffer();
    answer = await ask("/kept");
    check("the words are read back from the Durable Object's database", (await answer.text()) === "plum");

    // A room in a Durable Object: a request answered there, a stream the
    // object holds open, and a socket whose text reaches both, and which
    // has the object let go of the room's streams.
    answer = await ask("/rooms/lobby/hello");
    check("a request sent on to the object is answered by the application", (await answer.text()) === "hello from lobby");
    answer = await ask("/rooms/lobby/socket");
    check("a socket asked for without its upgrade is refused 426", answer.status === 426);
    await answer.arrayBuffer();
    answer = await ask("/rooms/lobby/socket", { headers: { Upgrade: "websocket", Origin: "https://evil.example" } });
    check(`a socket the object holds, opened from a page of another site, is refused 403, not ${answer.status}`, answer.status === 403);
    await answer.arrayBuffer();
    const stream = await ask("/rooms/lobby/stream");
    check("a stream the object holds is answered as one", stream.headers.get("content-type") === "text/event-stream");
    const events = stream.body.getReader();
    const opened = await ask("/rooms/lobby/socket", { headers: { Upgrade: "websocket" } });
    const socket = opened.webSocket;
    check("a socket is opened", opened.status === 101 && socket);
    if (socket) {
      socket.accept();
      const echoed = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(event.data), { once: true }));
      socket.send("hi");
      check("a socket's text reaches the sockets of its room", (await within(echoed)) === "hi");
      const event = await within(events.read());
      check("a socket's text reaches the streams of its room", new TextDecoder().decode(event?.value) === "data: hi\n\n");
      socket.send("end");
      const ended = await within(events.read());
      check("a stream the object lets go of ends", ended?.done === true);
      socket.close(1000, "done");
    }
    await events.cancel();
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}

console.log(failed.length === 0 ? "it conforms" : failed.join("\n"));
