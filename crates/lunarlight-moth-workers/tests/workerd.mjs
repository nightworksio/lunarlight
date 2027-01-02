// Builds the example application into a Worker, with this crate's worker.js as
// its main module, runs it inside workerd, and prints what failed of it, or
// that it conforms: its requests, the files port over R2, its job fired by a
// cron trigger, its queue's messages done, tried again, set aside and sent
// from an outbox in D1, an event's two receivers, a
// workflow whose steps Cloudflare's Workflows record, a stream of events and a
// WebSocket held in the isolate, the same stream answered in its Durable
// Object, the SQL of the object, typed calls to one and its alarm, and a room of sockets and streams the object
// holds, each guarded as any request, a room whose socket and stream open to a
// bearer token alone, a session kept in D1 until its lifetime is up; its health:
// liveness, readiness over D1, and doctor's report to an operator's bearer
// token alone; a counter written to an Analytics Engine dataset; the webhooks it
// sends, signed under two keys and never to an address inside; a change finished
// where its client hangs up; and how its glue
// shows itself, none of it with a binding.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, which is where
// `npm install miniflare` ran. The wasm-bindgen on the PATH must be the version in
// Cargo.lock, and says so where it is not.
import { execFileSync } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { Lost, onFreePort } from "../../lunarlight-moth/tests/hosts.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--example", "moth_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*moth_worker\.wasm"/)[0];
// The Worker whose objects hold a bot's session, which the guide quotes, is
// built for the target it runs on; no test asks it, as it reaches Discord.
execFileSync(
  "cargo",
  ["build", "--example", "gateway_worker", "--features", "gateway", "--target", "wasm32-unknown-unknown"],
  { cwd: crate, stdio: ["ignore", "pipe", "inherit"] },
);

// What failed, each in a line of its own.
const failed = [];
const check = (what, held) => {
  if (!held) failed.push(what);
};

// The key the Worker's bearer tokens are signed with, its secret TOKEN_KEY,
// and how long a session it begins lasts, its variable SESSION_SECONDS.
const tokenKey = "the operator's key of the tests, 32 bytes or more";
const sessionSeconds = 2;

// A bearer token of lunarlight-token's, made as the application's keys read
// one: a JWT whose type is its purpose, signed with HMAC-SHA256 under `key`. It
// is for `purpose`, of `subject`, issued `ago` seconds before now and lasting
// `lasts`.
const minted = ({ key = tokenKey, purpose = "operator", subject = "operator", ago = 0, lasts = 3600 } = {}) => {
  const iat = Math.floor(Date.now() / 1000) - ago;
  const written = (part) => Buffer.from(JSON.stringify(part)).toString("base64url");
  const header = written({ alg: "HS256", typ: `${purpose}+jwt`, kid: "ops-1" });
  const claims = written({ sub: subject, exp: iat + lasts, iat, jti: randomBytes(16).toString("base64url") });
  const signature = createHmac("sha256", key).update(`${header}.${claims}`).digest("base64url");
  return `${header}.${claims}.${signature}`;
};

// What `promise` comes to, or `undefined` where it takes longer than five
// seconds.
const within = (promise) => Promise.race([promise, sleep(5000).then(() => undefined)]);

// Whether `holds` comes to hold within `ms` milliseconds, asked again every
// fifty: what the Worker writes to its console reaches this script a while
// after the answer it wrote it in.
const eventually = async (holds, ms = 5000) => {
  const deadline = Date.now() + ms;
  while (!holds()) {
    if (Date.now() >= deadline) return false;
    await sleep(50);
  }
  return true;
};

// Each request the Worker sent out, which this script answers in the place of
// the host it was for.
const hooked = [];
const outside = async (request) => {
  hooked.push({ url: request.url, headers: Object.fromEntries(request.headers), body: await request.text() });
  return new Response("thanks");
};

// Each line the Worker wrote to its console, with the console's level.
const logged = [];

// The main module of the tests, in front of worker.js: it hands each event
// on as worker.js would take it, but with the WORK producer and each message
// of a batch watched, so that what the glue asks of the runtime is written
// to the console as a line of its own, and held to here exactly. The glue
// reaches a binding and a message by their members alone, so a stand-in of
// the same members is one to it.
const watch = `import worker, { Flow as Running } from "./worker.js";
export * from "./worker.js";

const said = (what, value) => console.log("watched " + what + " " + JSON.stringify(value));
const delay = (options) => (options === undefined ? "none" : options);
const work = (queue) => ({
  send(body, options) {
    said("send", { body, delaySeconds: delay(options?.delaySeconds) });
    return queue.send(body, options);
  },
  sendBatch(messages, options) {
    for (const { body, delaySeconds } of messages) said("send", { body, delaySeconds: delay(delaySeconds) });
    return queue.sendBatch(messages, options);
  },
});
const watched = (env) => new Proxy(env, { get: (env, name) => (name === "WORK" ? work(env.WORK) : env[name]) });
const member = (target, name) => {
  const value = Reflect.get(target, name, target);
  return typeof value === "function" ? value.bind(target) : value;
};
const message = (one, queue) =>
  new Proxy(one, {
    get(one, name) {
      if (name === "ack") {
        return () => {
          said("ack", { queue, body: one.body });
          return one.ack();
        };
      }
      if (name !== "retry") return member(one, name);
      return (options) => {
        said("retry", { body: one.body, attempts: one.attempts, options: delay(options) });
        return one.retry(options);
      };
    },
  });

// Each run of an instance the platform asks for, by the instance's id.
export class Flow extends Running {
  run(event, step) {
    said("run", event.payload.id);
    return super.run(event, step);
  }
}
const batch = (all) => new Proxy(all, { get: (all, name) => (name === "messages" ? all.messages.map((one) => message(one, all.queue)) : member(all, name)) });

export default {
  // A request that says so goes straight to an object, past the Worker's own
  // work for it.
  fetch: (request, env, ctx) =>
    request.headers.has("x-straight")
      ? env.HELD.get(env.HELD.idFromName("straight")).fetch(request)
      : worker.fetch(request, watched(env), ctx),
  scheduled: (event, env, ctx) => worker.scheduled(event, watched(env), ctx),
  queue: (all, env, ctx) => worker.queue(batch(all), watched(env), ctx),
};
`;

// What the watching main module wrote of what the glue asked, each line's
// value read back, of the kind `what`.
const watchedOf = (what) =>
  logged
    .map(({ message }) => message.match(new RegExp(`watched ${what} (.*)$`))?.[1])
    .filter((value) => value !== undefined)
    .map((value) => JSON.parse(value));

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
  // The Analytics Engine dataset of the tests, which takes the one data point
  // the counter writes and throws at any other, as the runtime throws at a
  // point it does not keep: Miniflare's own takes every point and keeps none.
  const point = JSON.stringify({ indexes: ["notes.counted"], blobs: ["route=/counted"], doubles: [1] });
  const dataset = `export default function () {
  return {
    writeDataPoint(point) {
      const written = JSON.stringify(point);
      if (written !== ${JSON.stringify(point)}) throw new Error("no data point of the counter's: " + written);
    },
  };
}`;
  // The Worker inside workerd, served on a free port, which the application is
  // told as the port it listens at, so that a request's Host names where it was
  // sent. Where workerd does not start, as when the port went to another socket
  // before it was bound, the Worker is served again on another port.
  const { port, worker } = await onFreePort(async (port) => {
    const worker = new Miniflare({
      host: "127.0.0.1",
      port,
      unsafeTriggerHandlers: true,
      cf: false,
      // What the Worker writes to its console goes to the standard error, so
      // that the standard output holds what this script says alone.
      handleRuntimeStdio(stdout, stderr) {
        stdout.pipe(process.stderr);
        stderr.pipe(process.stderr);
      },
      handleStructuredLogs({ level, message }) {
        logged.push({ level, message });
        process.stderr.write(`${level} ${message}\n`);
      },
      workers: [
        {
          name: "app",
          bindings: { PORT: String(port), TOKEN_KEY: tokenKey, SESSION_SECONDS: String(sessionSeconds) },
          modules: [
            { type: "ESModule", path: "watch.js", contents: watch },
            { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
            { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
            { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
            ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
          ],
          d1Databases: ["DB"],
          wrappedBindings: { METRICS: "metrics" },
          r2Buckets: ["FILES"],
          durableObjects: { HELD: { className: "Held", useSQLite: true } },
          workflows: { FLOWS: { name: "flows", className: "Flow" } },
          queueProducers: {
            WORK: { queueName: "work" },
            DEAD: { queueName: "dead" },
            MAILING: { queueName: "mailing" },
            COUNTING: { queueName: "counting" },
            ONCE: { queueName: "once" },
          },
          queueConsumers: {
            work: { maxBatchTimeout: 1, maxRetries: 5 },
            dead: { maxBatchTimeout: 1 },
            mailing: { maxBatchTimeout: 1, maxRetries: 5 },
            counting: { maxBatchTimeout: 1, maxRetries: 5 },
            once: { maxBatchTimeout: 1, maxRetries: 5 },
          },
          compatibilityDate: "2026-07-01",
          outboundService: outside,
        },
        { name: "metrics", modules: true, script: dataset },
      ],
    });
    try {
      await worker.ready;
    } catch (error) {
      await worker.dispose().catch(() => {});
      throw new Lost(String(error));
    }
    return { port, worker };
  });
  const ask = (path, init) => worker.dispatchFetch(`http://127.0.0.1:${port}${path}`, init);
  try {
    // A request, answered by the application, which the first event started.
    let answer = await ask("/hello");
    check("a request is answered by the application", answer.status === 200 && (await answer.text()) === "hello from a Worker");
    check("a request is answered with its id", answer.headers.has("x-request-id"));
    // Each line of the application's is written at the console's level of its own.
    const levels = [["debug", "debug"], ["info", "info"], ["warning", "warn"], ["error", "error"]];
    const line = (level) => logged.find(({ message }) => message.includes(`hello, at ${level}`));
    await eventually(() => levels.every(([level]) => line(level) !== undefined));
    // An object writes its level and its time as members of its own, by the
    // names Workers Logs indexes, where a text would begin with the word. How
    // the runtime prints an object, its quotes and its colours, is its own.
    const object = line("info")?.message ?? "";
    check(`a line is an object, not ${object}`, /level[^,]*INFO/.test(object));
    check(`a line is timed, not ${object}`, /timestamp[^,]*20\d\d-\d\d-\d\dT/.test(object));
    for (const [level, console] of levels) {
      check(`a line at ${level} is written at the console's ${console}, not ${line(level)?.level}`, line(level)?.level === console);
    }

    // A counter's points, written to Analytics Engine once each request is
    // answered, through waitUntil: the second request reads what the
    // first one's work wrote.
    answer = await ask("/counted");
    check("a counter is counted before anything was written", (await answer.text()) === "Analytics { written: Written { written: 0, refused: 0, failed: 0 }, .. }");
    await sleep(200);
    answer = await ask("/counted");
    check("a counter's point is written to Analytics Engine", (await answer.text()) === "Analytics { written: Written { written: 1, refused: 0, failed: 0 }, .. }");

    // An object does what its application left for after its answer itself.
    // It is asked past the Worker, which would do its own as it forwards.
    const straight = async () => {
      await sleep(200);
      const told = await (await ask("/rooms/straight/counted", { headers: { "x-straight": "1" } })).text();
      return Number(told.match(/ written: (\d+), refused: 0, failed: 0 /)?.[1]);
    };
    const [before, after] = [await straight(), await straight()];
    check(`an object's point is written once it answered, not ${before} and then ${after}`, after === before + 1);

    // How the Worker's glue shows itself: its Env, the Worker, what a
    // binding it lacks says, its queues and its workflows, none with a
    // binding.
    answer = await ask("/shown");
    const shown = await answer.text();
    check(
      `the Worker's glue shows itself without its bindings, not ${JSON.stringify(shown)}`,
      shown ===
        [
          "Env { .. }",
          'Worker { every: 60s, dead_letters: Some("DEAD"), .. }',
          'Some("unbound NOWHERE the Worker has no binding `NOWHERE`")',
          'WorkersQueues { queues: [QueueName("work"), QueueName("mailing"), QueueName("counting")] }',
          "WorkersWorkflows { .. }",
        ].join("\n"),
    );

    // Liveness and readiness, as a health check answers, which no cache
    // keeps; doctor's report to a bearer token of the operator's alone,
    // whose key it never prints.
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
    const operator = `Bearer ${minted()}`;
    const refusals = [
      [undefined, "Bearer"],
      ["Basic b3BlcmF0b3Ita2V5", "Bearer"],
      ["Bearer another-key", 'Bearer error="invalid_token"'],
      [`Bearer ${minted({ key: "another key" })}`, 'Bearer error="invalid_token"'],
      [`Bearer ${minted({ purpose: "magic-link" })}`, 'Bearer error="invalid_token"'],
      [`Bearer ${minted({ ago: 7200 })}`, 'Bearer error="invalid_token"'],
    ];
    for (const [authorization, challenge] of refusals) {
      const headers = authorization === undefined ? {} : { Authorization: authorization };
      const refused = await ask("/doctor", { headers });
      const said = `${refused.status} ${refused.headers.get("www-authenticate")}`;
      check(`doctor's report is refused 401 to ${authorization}, not ${said}`, said === `401 ${challenge}`);
      await refused.arrayBuffer();
    }
    const report = await health("/doctor", { headers: { Authorization: operator } });
    check(`doctor's report is answered to the operator, not ${report.status}`, report.status === 200 && report.type === "application/json");
    check("doctor's report is kept by no cache", report.cached === "no-store");
    check(`doctor's report never prints the token's key: ${report.body}`, !report.body.includes(tokenKey));
    try {
      const read = JSON.parse(report.body);
      const checks = read.checks.map((one) => `${one.id} ${one.status}`).join(", ");
      check(`doctor's report holds every check, not ${checks}`, read.status === "ok" && checks === "d1.reachable ok, token.key ok");
    } catch (error) {
      check(`doctor's report is JSON: ${error}`, false);
    }

    // Who a bearer token is of, admitted before the handler runs.
    answer = await ask("/whoami", { headers: { Authorization: operator } });
    check("a handler takes the bearer token its request was admitted with", (await answer.text()) === "operator");

    // A session begun at a sign-in, kept in D1, found by its cookie, and
    // refused once its lifetime is up, however much it is used.
    answer = await ask("/sign-in/ada", { method: "POST" });
    const cookie = (answer.headers.get("set-cookie") ?? "").split(";")[0];
    check(`a sign-in sets the session's cookie, not ${cookie}`, answer.status === 200 && cookie.startsWith("__Host-session="));
    await answer.arrayBuffer();
    answer = await ask("/me", { headers: { Cookie: cookie } });
    check("a handler takes the session its request was admitted with", (await answer.text()) === "ada");
    answer = await ask("/me");
    check(`a request with no session is refused 401, not ${answer.status}`, answer.status === 401);
    await answer.arrayBuffer();
    await sleep((sessionSeconds + 1) * 1000);
    answer = await ask("/me", { headers: { Cookie: cookie } });
    check(`a session past its lifetime is refused 401, not ${answer.status}`, answer.status === 401);
    await answer.arrayBuffer();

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
    // A cron trigger of a job's own, which fires it alone and for its instant.
    answer = await ask(`/cdn-cgi/handler/scheduled?cron=${encodeURIComponent("0 3 * * *")}&time=${due + 90_000}`);
    check("the firing of a job's own trigger runs", (await answer.text()) === "ok");
    answer = await ask("/fired");
    const own = await answer.text();
    check(`a job with a trigger of its own is fired by it alone, not ${JSON.stringify(own)}`, own.endsWith(`nightly ${due + 90_000}`) && own.split("nightly").length === 2);

    // A queue: a message done, sent with no delay of its own, which the
    // queue's would hold it back; one tried again after the three seconds
    // its handler named; one set aside, whose letter the dead-letter queue
    // takes; one held back two seconds before it is first delivered; and
    // one of bytes, which no message is read from, set aside with no text.
    for (const word of ["done", "again", "never", "later"]) {
      answer = await ask(`/queue/${word}`, { method: "POST" });
      check(`the message ${word} is sent`, answer.status === 202);
      await answer.arrayBuffer();
    }
    const producer = await worker.getQueueProducer("WORK", "app");
    await producer.send(new Uint8Array([1, 2, 3]), { contentType: "bytes" });
    // `polled` was sent to the queue the Worker keeps itself in D1, as it
    // started, which the first firing polled.
    const all = "again:2,dead:never,dead:unread,done:1,later:1,polled:1";
    let queued = "";
    for (let tries = 0; tries < 60 && queued !== all; tries += 1) {
      await sleep(250);
      queued = await (await ask("/queued")).text();
    }
    check(`the messages are done, tried again and set aside, not ${JSON.stringify(queued)}`, queued === all);
    // An outbox: a word kept in D1 with its message, in one transaction. The
    // same word is refused and leaves no second message, and nothing is sent
    // until a firing of the job that relays.
    for (const [word, status] of [
      ["placed", 202],
      ["placed", 409],
      ["paid", 202],
    ]) {
      answer = await ask(`/outbox/${word}`, { method: "POST" });
      check(`the word ${word} is answered ${status}, not ${answer.status}`, answer.status === status);
      await answer.arrayBuffer();
    }
    check("a message waits in the outbox until it is relayed", (await (await ask("/queued")).text()) === all);
    const relayed = due + 300_000;
    answer = await ask(`/cdn-cgi/handler/scheduled?cron=${encodeURIComponent("* * * * *")}&time=${relayed}`);
    check("the firing that relays runs", (await answer.text()) === "ok");
    const withPlaced = "again:2,dead:never,dead:unread,done:1,later:1,paid:1,placed:1,polled:1";
    for (let tries = 0; tries < 60 && queued !== withPlaced; tries += 1) {
      await sleep(250);
      queued = await (await ask("/queued")).text();
    }
    check(`each word kept is sent once, not ${JSON.stringify(queued)}`, queued === withPlaced);
    // The firing that polled the message says so, and the one that found none
    // says nothing.
    const polls = () => logged.map(({ message }) => message.match(/the queues were polled: .*? lost/)?.[0]).filter(Boolean);
    await eventually(() => polls().length > 0);
    const onePoll = "the queues were polled: 1 done, 0 to be tried again, 0 set aside, 0 lost";
    check(`a poll says what it came to where it handled a message, not ${JSON.stringify(polls())}`, polls().join() === onePoll);
    // Webhooks: an event written in D1 for two subscribers, sent by a firing.
    // It is signed under both keys of the one that takes it, and never sent
    // to the one whose address leads inside.
    answer = await ask("/hooks/told", { method: "POST" });
    check("a webhook is written", answer.status === 202);
    await answer.arrayBuffer();
    check("a webhook waits for its job", hooked.length === 0);
    answer = await ask(`/cdn-cgi/handler/scheduled?cron=${encodeURIComponent("* * * * *")}&time=${relayed + 300_000}`);
    check("the firing that sends the webhooks runs", (await answer.text()) === "ok");
    const kept = await (await ask("/hooks")).text();
    check(`each webhook leaves its record, not ${JSON.stringify(kept)}`, kept === "hooked:told:taken:thanks,inside:told:given_up:");
    check("one webhook left the Worker", hooked.length === 1);
    const [hook] = hooked;
    check("it is sent to its subscriber", hook?.url === "https://hooked.out-there/words");
    const signedBy = (key) =>
      `v1,${createHmac("sha256", key).update(`${hook.headers["webhook-id"]}.${hook.headers["webhook-timestamp"]}.${hook.body}`).digest("base64")}`;
    check("it carries its event's id", hook?.headers["webhook-id"] === "told");
    check(
      "it is signed under both keys",
      hook !== undefined && hook.headers["webhook-signature"] === `${signedBy("AAAAAAAA")} ${signedBy("BBBBBBBB")}`,
    );
    // One event and two receivers: each has it in a queue of its own, and the
    // one that is busy at its first try is tried again alone.
    answer = await ask("/paid/tea", { method: "POST" });
    check("the event is sent to each receiver", answer.status === 202);
    await answer.arrayBuffer();
    const received = () => queued.split(",").filter((said) => said.includes(":tea:")).join();
    for (let tries = 0; tries < 60 && received() !== "counting:tea:2,mailing:tea:1"; tries += 1) {
      await sleep(250);
      queued = await (await ask("/queued")).text();
    }
    check(`each receiver did the event, not ${JSON.stringify(received())}`, received() === "counting:tea:2,mailing:tea:1");
    // What the glue asked of the queue, word by word: the delay each
    // message was sent with, and the options of the first retry of the one
    // its handler tried again.
    const sentOf = (word) => watchedOf("send").filter(({ body }) => body.includes(`"${word}"`));
    const retriedOf = (word) => watchedOf("retry").filter(({ body }) => body.includes(`"${word}"`));
    await eventually(() => ["done", "later"].every((word) => sentOf(word).length > 0) && retriedOf("again").length > 0);
    const delays = (word) => JSON.stringify(sentOf(word).map(({ delaySeconds }) => delaySeconds));
    check(`the message with no delay is sent with none, not ${delays("done")}`, delays("done") === '["none"]');
    check(`the message held back is sent with its two seconds, not ${delays("later")}`, delays("later") === "[2]");
    const retried = retriedOf("again")[0];
    const retriedWith = JSON.stringify([retried?.attempts, retried?.options]);
    check(
      `the message tried again is retried at its first try after the three seconds named, not ${retriedWith}`,
      retriedWith === JSON.stringify([1, { delaySeconds: 3 }]),
    );
    // The same message delivered twice, the second time once the first was
    // acknowledged: both are acknowledged, and its work is done once.
    const twice = sentOf("done")[0]?.body;
    const once = await worker.getQueueProducer("ONCE", "app");
    const acknowledged = () => watchedOf("ack").filter(({ queue, body }) => queue === "once" && body === twice).length;
    for (const delivered of [1, 2]) {
      await once.send(twice);
      await eventually(() => acknowledged() >= delivered, 15000);
      check(`delivery ${delivered} of the message is acknowledged, not ${acknowledged()}`, acknowledged() === delivered);
    }
    queued = await (await ask("/queued")).text();
    const doneOnce = queued.split(",").filter((said) => said.startsWith("once:")).join();
    check(`a message delivered twice is done once, not ${JSON.stringify(doneOnce)}`, doneOnce === "once:done");

    // A workflow: an order whose charge is busy at its first try and done at
    // its second, a second later, and which cools off three seconds before it
    // is shipped, under the key of its shipping's try; one whose charge is
    // refused for good; one whose charge answers more than the platform
    // records, which the platform tries once and fails with its own error;
    // one whose charge is refused beside a sleep of a day, which it gives up;
    // one whose body says nothing of a charge the platform does not record;
    // and the first started again under its id, once the platform holds it.
    const order = async (id, word, status) => {
      answer = await ask(`/flows/${id}`, { method: "POST", body: word });
      check(`the order ${id} of ${word} is answered ${status}, not ${answer.status}`, answer.status === status);
      await answer.arrayBuffer();
    };
    const ordered = Date.now();
    await order("o-1", "milk", 201);
    await order("o-2", "never", 201);
    await order("o-4", "huge", 201);
    await order("o-6", "beside", 201);
    await order("o-7", "hushed", 201);
    const settled = async (id, tries = 60) => {
      let status = "";
      for (let tried = 0; tried < tries && status !== "done" && !status.startsWith("failed"); tried += 1) {
        await sleep(500);
        status = await (await ask(`/flows/${id}`)).text();
      }
      return status;
    };
    const done = await settled("o-1");
    const took = Date.now() - ordered;
    check(`the order comes to its end, not ${JSON.stringify(done)}`, done === "done");
    check(`the order cools off three seconds at least, not ${took} ms in all`, took >= 3000);
    const refused = await settled("o-2");
    check(`the order whose charge is refused fails, not ${JSON.stringify(refused)}`, refused === "failed: lunarlight-moth-workers: the run stopped, failed: the step `charge` failed: the card was refused");
    const beside = await settled("o-6");
    check(`the order whose charge is refused beside a day's sleep fails as well, not ${JSON.stringify(beside)}`, beside === refused);
    const huge = await settled("o-4", 10);
    check(`the order whose charge the platform does not record fails at its first try, not ${JSON.stringify(huge)}`, huge === "failed: Step charge-1/1-1 output is too large. Maximum allowed size is 1MiB.");
    // One whose body goes on past the charge the platform does not record has not
    // come to its end for that, and a line says so.
    const hushed = await settled("o-7", 10);
    check(`an order whose body keeps to itself that its charge stopped ends as the charge does, not ${JSON.stringify(hushed)}`, hushed === huge);
    const ended = "the body of `orders` ended its instance `o-7` in a run in which its step `charge` waits";
    const endings = () => logged.filter(({ message }) => message.includes(ended)).length;
    await eventually(() => endings() > 0);
    const endedOf = endings();
    check(`a line says once that the body ended before its step, not ${endedOf} times`, endedOf === 1);
    await order("o-1", "eggs", 200);
    answer = await ask("/flowed");
    const flowed = await answer.text();
    const [shipped, ...refunds] = flowed.split(",");
    check(
      `the order was shipped once, its charge done at its second try, of its first word, not ${JSON.stringify(shipped)}`,
      /^milk:2:orders\/o-1\/[0-9]{13}\/ship-1\/1$/.test(shipped),
    );
    // Only a charge that failed is refunded, at the refund's second try, and not one
    // the platform could not record.
    const refunded = refunds.map((said) => said.replace(/\/[0-9]{13}\//, "/then/")).join(",");
    check(
      `each charge that was refused is refunded before its order fails, not ${JSON.stringify(refunds)}`,
      refunded === "refunded:2:orders/o-2/then/refund-1/2,refunded:2:orders/o-6/then/refund-1/2",
    );
    answer = await ask("/flows/o-3");
    check("an order never started is not found", answer.status === 404);
    await answer.arrayBuffer();

    // Cloudflare says that a run may be let go of over a sleep and called again,
    // and does not promise it. Here the run stays in memory over its waits, so
    // whatever waits for another version waits without a last pass.
    const runs = watchedOf("run").filter((id) => id === "o-1").length;
    check(`the order runs once over its sleeps, not ${runs} times`, runs === 1);

    // An order this version cannot read, as another may have written it, is
    // left open, and a line says that it waits, once.
    answer = await ask("/flows/o-5/torn", { method: "POST" });
    check(`an order whose word is no text is started, not ${answer.status}`, answer.status === 201);
    await answer.arrayBuffer();
    const untold = "the instance `o-5` of `orders` waits for a version that reads its input, after pass 1";
    const toldOf = () => logged.filter(({ message }) => message.includes(untold)).length;
    for (let tried = 0; tried < 60 && toldOf() === 0; tried += 1) await sleep(500);
    check(`a line says once that the order waits, not ${toldOf()} times`, toldOf() === 1);
    answer = await ask("/flows/o-5");
    const tornStatus = await answer.text();
    check(`the order that waits has not failed, not ${JSON.stringify(tornStatus)}`, ["running", "waiting"].includes(tornStatus));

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
    check(
      "the host says at the console's error that a socket was asked for without its upgrade",
      await eventually(() =>
        logged.some(
          ({ level, message }) =>
            level === "error" &&
            message.includes("lunarlight-moth-workers: a WebSocket was opened for a request that asks for no upgrade"),
        ),
      ),
    );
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
      // A frame answered to its socket alone with how the socket, the
      // frame and the object show themselves: the room's tags, the
      // frame's kind and length, and the one stream the object holds.
      const shows = async (frame) => {
        const answered = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(event.data), { once: true }));
        socket.send(frame);
        return within(answered);
      };
      const object = "Object { streams: 1, .. }";
      const text = await shows("shown");
      check(`a socket, its text and its object show no more than their kind, not ${text}`, text === `Socket { tags: ["lobby"], .. } Text(5 bytes) ${object}`);
      const bytes = await shows(new Uint8Array([1, 2, 3]));
      check(`a socket's binary frame shows its length alone, not ${bytes}`, bytes === `Socket { tags: ["lobby"], .. } Bytes(3 bytes) ${object}`);
      const echoed = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(event.data), { once: true }));
      socket.send("hi");
      check("a socket's text reaches the sockets of its room", (await within(echoed)) === "hi");
      const event = await within(events.read());
      check("a socket's text reaches the streams of its room", new TextDecoder().decode(event?.value) === "data: hi\n\n");
      // A frame of three bytes, what a close with a code no endpoint sends
      // says, and a close of the object's own, each to its socket alone.
      const binary = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(event.data), { once: true }));
      socket.send("bytes");
      const three = await within(binary);
      check(`a socket is sent bytes, not ${three}`, three instanceof ArrayBuffer && [...new Uint8Array(three)].join() === "1,2,3");
      const unsent = await shows("unsent");
      check(`a close with a code no endpoint sends is unsent, and says why, not ${unsent}`, /^unsent the connection took nothing: \S/.test(unsent ?? ""));
      const other = (await ask("/rooms/lobby/socket", { headers: { Upgrade: "websocket" } })).webSocket;
      check("a second socket is opened", other);
      if (other) {
        other.accept();
        const shut = new Promise((resolve) => other.addEventListener("close", (event) => resolve(`${event.code} ${event.reason}`), { once: true }));
        other.send("close");
        const closed = await within(shut);
        check(`the object closes a socket, not ${closed}`, closed === "4000 bye");
        const told = await within(events.read());
        check(`a socket's close reaches the streams of its room, not ${told?.value}`, new TextDecoder().decode(told?.value) === "data: closed 4000 bye\n\n");
      }
      socket.send("end");
      const ended = await within(events.read());
      check("a stream the object lets go of ends", ended?.done === true);
      socket.close(1000, "done");
    }
    await events.cancel();

    // A tally in a Durable Object, asked by typed calls: it adds, fails as
    // its application says, and its alarm is set, moved and cleared.
    const tally = async (asked) => (await ask(`/tallies/tea/${asked}`, { method: "POST" })).text();
    for (const [asked, told] of [
      ["add", "1 false"],
      ["fail", "after Some(1.5s)"],
      ["later", "1 true"],
      ["clear", "1 false"],
      ["later", "1 true"],
      ["soon", "1 true"],
    ]) {
      const found = await tally(asked);
      check(`a tally asked to ${asked} tells ${told}, not ${found}`, found === told);
    }
    const tallies = await (await ask("/tallies")).text();
    check(`the objects a Worker calls show no binding, not ${tallies}`, tallies === "Objects { .. }");
    // The alarm's first try fails, so the platform fires it again two seconds
    // later, and its work is done once.
    let stands = "";
    for (let tries = 0; tries < 60 && stands !== "11 false"; tries += 1) {
      await sleep(250);
      stands = await tally("read");
    }
    check(`an alarm whose work failed is fired again, not ${stands}`, stands === "11 false");
    check("the alarm's failure is said", logged.some(({ level, message }) => level === "error" && message.includes("the platform fires it again: the first try of an alarm")));

    // A room whose socket and stream the connections open to a bearer
    // token alone, which the application admitted beside its request.
    answer = await ask("/rooms/private/stream");
    const unread = `${answer.status} ${answer.headers.get("www-authenticate")}`;
    check(`a private room's stream is refused 401 with no token, not ${unread}`, unread === "401 Bearer");
    await answer.arrayBuffer();
    const read = await ask("/rooms/private/stream", { headers: { Authorization: operator } });
    check(
      `a private room's stream opens to the operator's token, not ${read.status}`,
      read.status === 200 && read.headers.get("content-type") === "text/event-stream",
    );
    await read.body?.cancel();
    answer = await ask("/rooms/private/socket", { headers: { Upgrade: "websocket" } });
    const challenged = `${answer.status} ${answer.headers.get("www-authenticate")}`;
    check(`a private room's socket is refused 401 with no token, not ${challenged}`, challenged === "401 Bearer");
    await answer.arrayBuffer();
    const admitted = await ask("/rooms/private/socket", { headers: { Upgrade: "websocket", Authorization: operator } });
    check(`a private room's socket opens to the operator's token, not ${admitted.status}`, admitted.status === 101 && admitted.webSocket);
    if (admitted.webSocket) {
      admitted.webSocket.accept();
      admitted.webSocket.close(1000, "done");
    }

    // A client that hangs up on a request with a key has its work done all the same,
    // and is given its answer when it sends it again.
    const slow = { method: "POST", headers: { "Idempotency-Key": "a" } };
    const left = ask("/slow/plum", { ...slow, signal: AbortSignal.timeout(200) });
    check("a client hangs up before it is answered", await left.then(() => false, () => true));
    const written = async () => (await (await ask("/notes")).text()).split(",").filter((word) => word === "plum").length;
    let times = 0;
    for (let tries = 0; tries < 40 && times === 0; tries += 1) {
      await sleep(250);
      times = await written();
    }
    check(`what it asked for is done, not ${times} times`, times === 1);
    answer = await ask("/slow/plum", slow);
    check(`it is given the answer when it asks again, not ${answer.status}`, answer.status === 201);
    await answer.arrayBuffer();
    check("and it is done once", (await written()) === 1);

    // A panic is a line on the console, with the password it says withheld. It traps, which is
    // the end of the module's instance: the request may never be answered, and what comes
    // after it may fail too. So it is asked last, its line alone is waited for and not its
    // answer, and nothing is asked of the Worker again before it is ended.
    const broke = () => logged.filter(({ message }) => message.includes("it broke, password="));
    ask("/panics").catch(() => {});
    await eventually(() => broke().length > 0, 60_000);
    const lines = broke().map(({ level, message }) => `${level} ${message}`);
    check(
      `a panic is said at the console's error, its password withheld, not ${JSON.stringify(lines)}`,
      lines.length > 0 && lines.every((line) => line.startsWith("error ") && !line.includes("hunter2")),
    );
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}

console.log(failed.length === 0 ? "it conforms" : failed.join("\n"));
