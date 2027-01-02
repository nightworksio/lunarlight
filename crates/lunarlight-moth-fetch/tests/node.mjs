// Builds the example `conformance_fetch`, the application every host is held to, into
// one module, serves it in Node through this crate's fetch.js and node.js, and asks it
// the shared suite of vectors/moth/hosts/ over HTTP; then what this host adds: the ports
// handed in, the limits it reads, its jobs run by their names, a job of a moment due
// first and run once its moment came, and a job an answer wakes,
// handed to the `wake` handed in and else run within `waitUntil`, and the work after
// it; and a body that trickles in past its time, answered 408 and said. Prints that it conforms,
// or each answer that was not the one its case expects.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { conform, leaving, listening, overHttp, said, waking, wakingLeft } from "../../lunarlight-moth/tests/hosts.mjs";
import { finished, waitedFor } from "./keys.mjs";

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--locked", "--example", "conformance_fetch", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*conformance_fetch\.wasm"/)[0]);

// What the application and the host wrote to the console, each line as the text
// of what it was handed, kept for the suite and written to the standard error, so
// that the standard output holds what this script says alone.
let log = "";
for (const level of ["debug", "info", "warn", "error"]) {
  console[level] = (...parts) => {
    const line = parts.map((part) => (typeof part === "string" ? part : JSON.stringify(part))).join(" ");
    log += `${line}\n`;
    process.stderr.write(`${line}\n`);
  };
}

// The ports the application is built with: a variable, a secret, and the runtime's own
// `fetch`.
const ports = {
  vars: { REGION: "eu-west" },
  // One secret is held, one answered by a promise, and one refused by one.
  secret: (name) => {
    if (name === "LATER") return Promise.resolve("correct horse");
    if (name === "REFUSED") return Promise.reject(new Error("the store refused hunter2"));
    return name === "TOKEN" ? "hunter2" : undefined;
  },
  fetch: (request) => fetch(request),
  // What the application makes ports of its own from: a model, a stream handed in as
  // `null`, which is none, and a database of one kind alone.
  ai: "a model",
  streams: null,
  sql: (kind) => (kind === "d1" ? "a database" : undefined),
  kv: (kind) => (kind === "deno" ? "a store" : undefined),
};

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
const failures = [];
const check = (what, held) => {
  if (!held) failures.push(what);
};
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "app", wasm]);
  copyFileSync(join(crate, "fetch.js"), join(out, "fetch.js"));
  copyFileSync(join(crate, "node.js"), join(out, "node.js"));
  copyFileSync(join(crate, "sockets.js"), join(out, "sockets.js"));
  const app = await import(join(out, "app.js"));
  app.initSync({ module: readFileSync(join(out, "app_bg.wasm")) });
  const { host, every } = await import(join(out, "fetch.js"));
  const { listen } = await import(join(out, "node.js"));
  const { connect, outward } = await import(join(out, "sockets.js"));

  const served = host(app, ports);
  const server = await listen(served, { hostname: "127.0.0.1" });
  const { port } = server.address();
  try {
    const send = overHttp(port);
    await listening(send);
    // A panic traps, and Node answers nothing in the application's place.
    failures.push(...(await conform(send, { unwinds: false, files: false, leave: leaving(port, () => log) })));

    // One sent again waits for the first of its key, and the work of one whose client
    // hung up goes on.
    failures.push(...(await waitedFor(send)), ...(await finished(send, port)));

    // The work of such a one alone is handed to `waitUntil`, before it is answered.
    const keyed = (path, key) => new Request(`http://localhost${path}`, { method: "POST", headers: { "idempotency-key": `"${key}"` } });
    for (const [path, lasting] of [["/finished", 1], ["/waited", 0]]) {
      const held = [];
      let answered = false;
      const given = { client: "127.0.0.1", waitUntil: (work) => held.push(work) };
      const answering = served.fetch(keyed(path, "lasts"), given).then((answer) => {
        answered = true;
        return answer.status;
      });
      await sleep(250);
      check(`work of ${path} handed to waitUntil before it is answered: ${held.length}, ${answered}`, held.length === lasting && !answered);
      const status = await answering;
      check(`the answer of ${path}: ${status}`, status === 200);
      // What is waited for ends as the work does.
      await Promise.all(held);
    }

    // Without one, a Worker is told so once, and a process never.
    const unwaited = host(app, ports);
    const toldOf = async (path, key) => {
      const from = log.length;
      await unwaited.fetch(keyed(path, key), { client: "127.0.0.1" });
      return log.slice(from).split("no `waitUntil` is handed in").length - 1;
    };
    const lines = [await toldOf("/finished", "process")];
    globalThis.WebSocketPair = class {};
    try {
      lines.push(await toldOf("/waited", "ordinary"), await toldOf("/finished", "first"), await toldOf("/finished", "second"));
    } finally {
      delete globalThis.WebSocketPair;
    }
    check(`the lines of work nothing waits for: ${lines}`, `${lines}` === "0,0,1,0");

    // In an isolate of a Worker, a request that misses too many of its own beats is taken to
    // be cut, and let go of: a call of a Durable Object, whose timers wait while it reads its
    // storage, may miss many more than another. Here no time passes: a beat, a timer of 250 ms,
    // never goes off for the first of two requests, and goes off at once for the second, thirty
    // times, more than an ordinary request may miss and fewer than an object's; and the work of
    // both, half a second of waiting, is over once it is said to be. One that is let go of has
    // the timer of its work cleared.
    const { setTimeout: timing, clearTimeout: clearing } = globalThis;
    const MISSED = 30;
    // What `promise` comes to. The limit is for a failure alone, which would wait without end.
    const inTime = async (promise, what) => {
      const settled = new AbortController();
      try {
        return await Promise.race([promise, sleep(60_000, `${what} never came`, { signal: settled.signal })]);
      } finally {
        settled.abort();
      }
    };
    const unheard = async (given) => {
      const works = [];
      const cleared = new Set();
      let [beats, working, missed] = [-1, () => {}, () => {}];
      const began = () => new Promise((done) => (working = done));
      globalThis.WebSocketPair = class {};
      globalThis.setTimeout = (then, after, ...rest) => {
        const timer = {};
        if (after === 500) {
          works.push({ then, timer });
          working();
          return timer;
        }
        if (after !== 250) return timing(then, after, ...rest);
        // None is counted until the second request is there.
        if (beats < 0) return timer;
        beats += 1;
        if (beats <= MISSED) return timing(then, 0);
        missed();
        return timer;
      };
      globalThis.clearTimeout = (timer) => {
        cleared.add(timer);
        clearing(timer);
      };
      const slow = (given) => {
        const request = new Request("http://localhost/slow");
        return served.fetch(request, { ...given, waitUntil: (work) => void work.catch(() => {}) }).then(({ status }) => status);
      };
      try {
        const waits = began();
        const first = slow(given);
        await inTime(waits, "the work of the first");
        beats = 0;
        const all = new Promise((done) => (missed = done));
        const second = slow({ object: true });
        await inTime(all, "the beats of the second");
        const gone = cleared.has(works[0]?.timer);
        for (const { then } of works) then();
        const other = await inTime(second, "the second's answer");
        return `${gone ? "let go of" : await inTime(first, "the first's answer")} beside ${other}`;
      } finally {
        globalThis.setTimeout = timing;
        globalThis.clearTimeout = clearing;
        delete globalThis.WebSocketPair;
      }
    };
    const heard = [await unheard({}), await unheard({ object: true })];
    check(`a request whose beats stop, and a call of an object's: ${heard}`, `${heard}` === "let go of beside 200,200 beside 200");

    // The ports handed in.
    const get = (path) => send({ method: "GET", path, headers: [["host", "localhost"]], body: "" });
    const region = await get("/region");
    check(`the variable handed in: ${region.status} ${region.body}`, region.status === 200 && region.body === "eu-west");
    const token = await get("/token");
    check(`the secret handed in: ${token.status} ${token.body}`, token.status === 200 && token.body === "7");
    const probed = await get("/ports");
    const told = "Ports { .. }\npacks false\na model\nunbound streams unbound: no port `streams` was handed in\na database\nunbound sql(pg) unbound: no port `sql(pg)` was handed in\na store\nunported unbound true: no port `connect` was handed in\nunported unbound true: no port `checked` was handed in\nunported unbound true: no port `dialled` was handed in\n13\nunbound secret(REFUSED) unbound: no port `secret(REFUSED)` was handed in";
    check(`each other port: ${probed.status} ${JSON.stringify(probed.body)}`, probed.status === 200 && probed.body === told);

    // The sockets handed in, and the module's own rules of what is out on the internet.
    const dialling = await (await host(app, { ...ports, connect, checked: outward(app).fetch, dialled: outward(app).connect }).fetch(new Request("http://localhost/ports"), {})).text();
    check(`the sockets handed in: ${dialling}`, dialling.includes("\nmade\nmade\nmade\n"));
    const addresses = ["1.1.1.1", "2606:4700::1111", "10.0.0.7", "::1", "::ffff:10.0.0.7", "169.254.169.254", "localhost", ""];
    const judged = addresses.map((address) => app.mothPublic(address));
    check(`which addresses are out on the internet: ${judged}`, `${judged}` === "true,true,false,false,false,false,false,false");
    for (const near of ["127.0.0.1", "localhost", "[::ffff:127.0.0.1]", "0x7f000001", "2130706433"]) {
      const reached = await outward(app).fetch(`http://${near}:${port}/region`).then(
        (answer) => answer.status,
        (error) => error.message,
      );
      check(`this machine is not out on the internet, as ${near}: ${reached}`, String(reached).includes("not out on the internet"));
    }

    // An application for each set of ports: a second is built with its own, and the
    // first goes on with the ones it has.
    const other = host(app, { ...ports, vars: { REGION: "us-east" } });
    const regionOf = async (application) => (await application.fetch(new Request("http://localhost/region"), {})).text();
    const regions = [await regionOf(served), await regionOf(other), await regionOf(served)];
    check(`an application for each set of ports: ${regions}`, `${regions}` === "eu-west,us-east,eu-west");
    // One that cannot be built answers alone, and is built again at its next event.
    const halted = { ...ports, vars: {} };
    const halting = host(app, halted);
    const building = log.length;
    const unbuilt = await halting.fetch(new Request("http://localhost/region"), {});
    const unsaid = log.slice(building);
    check(`the host says the application could not be built: ${unsaid}`, unsaid.includes("lunarlight-moth-fetch: the application could not be built"));
    halted.vars = { REGION: "sa-east" };
    const rebuilt = await regionOf(halting);
    check(`an application that could not be built: ${unbuilt.status} ${rebuilt}`, unbuilt.status === 503 && rebuilt === "sa-east");

    // The limits the host keeps to.
    const limits = await served.limits();
    const kept = JSON.stringify(limits);
    check(`the limits: ${kept}`, kept === JSON.stringify({ body: 16, connections: 512, read: 30_000, held: 60_000 }));

    // The jobs, run by their names.
    const jobs = JSON.stringify(await served.jobs());
    check(`the jobs: ${jobs}`, jobs === JSON.stringify([{ name: "tick", every: 3_600_000 }, { name: "chime", every: 3_600_000 }, { name: "post" }]));
    // The moment of `post`, which came long ago, is due before the next tick at a
    // first look. After a run, it is looked at again a minute later, unless the
    // tick comes sooner.
    const moment = 1_700_000_000_000;
    const first = await served.next();
    check(`the job of a moment that came is due first: ${JSON.stringify(first)}`, first?.name === "post" && first.at === moment);
    const now = Date.now();
    const next = await served.next(now);
    const minute = 60_000;
    const looked = next?.name === "post" && next.at >= now + minute && next.at <= Date.now() + minute;
    const ticks = next?.name === "tick" && next.at > now && next.at <= Date.now() + minute;
    check(`the job due first after a run: ${JSON.stringify(next)}`, looked || ticks);
    const posting = log.length;
    await served.run("post", moment);
    check("a job of a moment that came runs", log.slice(posting).includes("posted"));
    const before = log.length;
    await served.run("tick", now);
    check("a job run by its name says it ran", log.slice(before).includes("ticked"));
    const unknown = await served.run("tock").then(
      () => "ran",
      (error) => String(error),
    );
    check(`a job of no name the application has: ${unknown}`, unknown.includes("lunarlight-moth-fetch") && unknown !== "ran");
    const untimed = await served.run("tick", 1.5).then(
      () => "ran",
      (error) => String(error),
    );
    check(`a job for no instant: ${untimed}`, untimed.includes("no whole number"));

    // A job an answer wakes, handed to the `wake` handed in.
    const woken = [];
    const at = Date.now() + 200;
    const asked = new Request(`http://localhost/wake?at=${at}`, { method: "POST" });
    const answer = await served.fetch(asked, { wake: (job, when) => woken.push([job, when]) });
    check(`an answer that wakes a job: ${answer.status}`, answer.status === 200 && (await answer.text()) === "woken");
    check(`the job it wakes is handed to wake: ${JSON.stringify(woken)}`, JSON.stringify(woken) === JSON.stringify([["tick", at]]));

    // And, where none is handed in, run at its instant within `waitUntil`.
    const waited = [];
    const ticked = log.length;
    const late = new Request(`http://localhost/wake?at=${Date.now() + 200}`, { method: "POST" });
    await served.fetch(late, { waitUntil: (work) => waited.push(work) });
    check(`the job it wakes waits within waitUntil: ${waited.length}`, waited.length === 1);
    await Promise.all(waited);
    check("the job it wakes runs at its instant", log.slice(ticked).includes("ticked"));
    // And the work the application does once that job has run, handed to `waitUntil`
    // as well, after it.
    check(`the work after the job it wakes waits within waitUntil: ${waited.length}`, waited.length === 2);
    await Promise.all(waited);
    const woke = log.slice(ticked);
    const afterTick = woke.indexOf("after the tick");
    check("the work after the job it wakes is done after it", afterTick >= 0 && afterTick > woke.indexOf("ticked"));

    // A job that wakes another as it is run by its name: handed to `wake`, or run
    // within `waitUntil`.
    const left = [];
    await served.run("chime", now, { wake: (job, when) => left.push([job, when]) });
    check(`the job a job wakes is handed to wake: ${JSON.stringify(left)}`, left.length === 1 && left[0][0] === "tick" && left[0][1] >= now);
    const chained = [];
    const chimed = log.length;
    await served.run("chime", now, { waitUntil: (work) => chained.push(work) });
    await Promise.all(chained);
    const chime = log.slice(chimed);
    check("the job a job wakes runs after it", chime.includes("chimed") && chime.indexOf("ticked") > chime.indexOf("chimed"));

    // And the suite's own way of asking, over HTTP, where the work runs by itself.
    failures.push(...(await waking(send, () => log)), ...(await wakingLeft(send, () => log)));

    // A body that trickles in, a byte a second, past the five seconds the application
    // reads one in is answered 408, and the stream it came through is cancelled.
    let cancelled = false;
    let trickling;
    const trickle = new ReadableStream({
      start(controller) {
        trickling = setInterval(() => controller.enqueue(new TextEncoder().encode("p")), 1_000);
      },
      cancel() {
        cancelled = true;
        clearInterval(trickling);
      },
    });
    const slow = new Request("http://localhost/echo", { method: "POST", body: trickle, duplex: "half" });
    const refused = await served.fetch(slow, {});
    clearInterval(trickling);
    check(`a body that trickles in past its time: ${refused.status}`, refused.status === 408);
    check("the host says the body did not arrive in time", log.includes("the request's body did not arrive in time"));
    check("the body that trickled in past its time is cancelled", cancelled);

    // A panic, in an instance of its own, as it ends one: what it says is written with
    // the secrets withheld of each application that started, whichever panicked, and a
    // second that could not be built takes none of the first's rules away.
    const [alpha, beta] = ["alpha horse battery staple", "beta zebra lantern orchard"];
    const panicked = async (instance, others, say) => {
      const apart = await import(`${join(out, "app.js")}?${instance}`);
      apart.initSync({ module: readFileSync(join(out, "app_bg.wasm")) });
      const first = host(apart, { ...ports, vars: { ...ports.vars, HIDDEN: alpha } });
      const asked = new Request(`http://localhost/panics?say=${encodeURIComponent(say)}`);
      await regionOf(first);
      for (const vars of others) await host(apart, { ...ports, vars }).fetch(new Request("http://localhost/region"), {});
      const from = log.length;
      let trapped;
      const trap = new Promise((done) => {
        trapped = done;
      });
      // The runtime is told of the trap, and the request is never answered.
      process.on("unhandledRejection", trapped).on("uncaughtException", trapped);
      first.fetch(asked, {}).then(trapped, trapped);
      await Promise.race([trap, sleep(5_000)]);
      process.off("unhandledRejection", trapped).off("uncaughtException", trapped);
      return log.slice(from);
    };
    const beside = await panicked("unbuilt", [{}], `it held ${alpha} here`);
    check(`a panic beside an application that could not be built: ${beside}`, beside.includes("it held ") && !beside.includes(alpha));
    const two = { ...ports.vars, HIDDEN: beta };
    const neither = await panicked("two", [two], `it held ${alpha} and ${beta}`);
    check(
      `a panic where two applications started: ${neither}`,
      neither.includes("a panic at ") && !neither.includes(alpha) && !neither.includes(beta),
    );

    // The jobs run each at its instant until they are stopped.
    const stop = every(served);
    await sleep(100);
    stop();
  } finally {
    server.close();
    server.closeAllConnections();
  }
} finally {
  rmSync(out, { recursive: true });
}
said(failures);
