// Builds the suites into a Worker, runs it inside workerd against a server on this machine for
// each case, and prints what it says.
//
// The arguments are the certificate of the authority the Worker trusts, the certificate it signed
// for `localhost`, which every server shows, and that certificate's key, each in DER. Miniflare is
// found in the directory LUNARLIGHT_MINIFLARE names, where `npm install miniflare` ran, and `ws`,
// the WebSocket server the suite is held to, beside it: Miniflare depends on it, at the version the
// lockfile in .github/workerd pins. The wasm-bindgen on the PATH must be the version in Cargo.lock,
// and says so where it is not.
import { execFileSync } from "node:child_process";
import { X509Certificate, createPrivateKey } from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer as createHttp } from "node:http";
import { createRequire } from "node:module";
import { createServer as createTcp } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { TLSSocket } from "node:tls";

const required = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"));
const { Miniflare } = required("miniflare");
const { WebSocketServer } = required("ws");

// How many servers wait for a case: more than the suites have cases.
const SERVERS = 32;
// How long a pause is: long enough for a read begun before it to wait.
const PAUSE = 100;
// How long a server waits for its script, and then for a case to keep it.
const PATIENCE = 10_000;

// How long the Worker may go without beginning or ending a case before it is taken as stuck, and
// the run as failed: longer than a case waits for its server.
const STUCK = 3 * PATIENCE;

// The Worker's `chunky` is `connect` with a chunk of nothing handed out before each chunk the socket
// reads. Its `fetch` throws for the one URL whose path is `/quoted`, and quotes it as it does: what
// the platform says of a URL it cannot reach differs from one version of it to the next.
const WORKER = `
import { connect } from "cloudflare:sockets";
import { timers } from "./timers.mjs";
import { conformance, initSync } from "./suite.js";
import module from "./suite_bg.wasm";
initSync({ module });
const reached = globalThis.fetch;
globalThis.fetch = async (asked, options) => {
  const url = asked.url ?? String(asked);
  if (new URL(url).pathname === "/quoted") throw new Error("no way to " + url);
  return reached(asked, options);
};
function chunky(address, options) {
  const socket = connect(address, options);
  const nothingFirst = new TransformStream({
    transform(chunk, controller) {
      controller.enqueue(new Uint8Array(0));
      controller.enqueue(chunk);
    },
  });
  return {
    readable: socket.readable.pipeThrough(nothingFirst),
    writable: socket.writable,
    opened: socket.opened,
    closed: socket.closed,
    close: () => socket.close(),
    startTls: (options) => socket.startTls(options),
  };
}
export default {
  async fetch(request) {
    const { control, ports } = await request.json();
    return new Response(await conformance(control, ports, connect, chunky, timers));
  },
};`;

// The module that counts the timers the suites set, beside the hosted service.
const TIMERS = join(import.meta.dirname, "../../lunarlight-egress/tests/hosted/timers.mjs");

const [authority, served, key] = process.argv.slice(2).map((path) => readFileSync(path));
const shown = {
  cert: new X509Certificate(served).toString(),
  key: createPrivateKey({ key, format: "der", type: "pkcs8" }).export({ format: "pem", type: "pkcs8" }),
};

/** Each port's script, and what its server said of it, each a promise kept as it comes. */
const cases = new Map();
function slot(port) {
  if (!cases.has(port)) {
    const told = {};
    told.script = new Promise((resolve) => (told.tell = resolve));
    told.verdict = new Promise((resolve) => (told.judge = resolve));
    cases.set(port, told);
  }
  return cases.get(port);
}

/** Fails once the Worker went `STUCK` milliseconds without a case begun or ended, as `stirred` counts. */
let fail;
const stuck = new Promise((_, failed) => (fail = failed));
stuck.catch(() => {});
let quiet;
function stirred() {
  clearTimeout(quiet);
  quiet = setTimeout(() => fail(new Error("the Worker began and ended no case in time")), STUCK);
  quiet.unref();
}

/** `promise`, or a failure that says `why` once `milliseconds` have passed. */
function within(promise, milliseconds, why) {
  let timer;
  const late = new Promise((_, failed) => (timer = setTimeout(() => failed(new Error(why)), milliseconds)));
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

const bytes = (numbers) => Buffer.from(numbers);
const quoted = (buffer) => JSON.stringify(buffer.toString());

/** What a socket receives, taken as many bytes at a time as are asked for. */
class Reader {
  constructor(socket) {
    this.socket = socket;
    this.held = Buffer.alloc(0);
    this.ended = false;
    this.waiting = undefined;
    this.data = (chunk) => {
      this.held = Buffer.concat([this.held, chunk]);
      this.wake();
    };
    this.end = () => {
      this.ended = true;
      this.wake();
    };
    socket.on("data", this.data);
    socket.on("end", this.end);
  }

  wake() {
    const waiting = this.waiting;
    this.waiting = undefined;
    waiting?.();
  }

  async take(count) {
    while (this.held.length < count) {
      if (this.ended) throw new Error(`the stream ended after ${quoted(this.held)}`);
      await new Promise((resolve) => (this.waiting = resolve));
    }
    const taken = this.held.subarray(0, count);
    this.held = this.held.subarray(count);
    return taken;
  }

  /** Done once the other side ended the stream, with nothing sent before. */
  async finished() {
    while (!this.ended) await new Promise((resolve) => (this.waiting = resolve));
    if (this.held.length > 0) throw new Error(`it heard ${quoted(this.held)} before the stream ended`);
  }

  /** Leaves the socket to what takes it over next, with nothing it received unread. */
  leave() {
    this.socket.off("data", this.data);
    this.socket.off("end", this.end);
    this.socket.pause();
    if (this.held.length > 0) throw new Error(`${quoted(this.held)} came before TLS began`);
  }
}

/** `socket` secured as the server, with the certificate for `localhost`. */
async function secured(socket) {
  const secure = new TLSSocket(socket, { isServer: true, ...shown });
  // A failure after TLS began is the case's to see, through what it reads.
  secure.on("error", () => {});
  await once(secure, "secure");
  return secure;
}

/** Keeps a stream's script. */
async function stream(socket, { tls, script }) {
  let at = tls ? await secured(socket) : socket;
  let reader = new Reader(at);
  for (const [step, numbers] of script) {
    if (step === "sends") {
      await new Promise((done, failed) => at.write(bytes(numbers), (error) => (error ? failed(error) : done())));
    } else if (step === "hears") {
      const heard = await reader.take(numbers.length);
      const expected = bytes(numbers);
      if (!heard.equals(expected)) throw new Error(`it heard ${quoted(heard)}, not ${quoted(expected)}`);
    } else if (step === "tls") {
      reader.leave();
      at = await secured(at);
      reader = new Reader(at);
    } else if (step === "pauses") {
      await sleep(PAUSE);
    } else if (step === "closes") {
      at.end();
    } else if (step === "ends") {
      await reader.finished();
    }
  }
}

/** What a WebSocket's server heard, a message, a pong or a close, taken in turn. */
class Heard {
  constructor(socket) {
    this.queue = [];
    this.waiting = undefined;
    socket.on("message", (data, binary) => this.push([binary ? "binary" : "text", [...data]]));
    socket.on("pong", () => this.push(["heard"]));
    socket.on("close", (code) => this.push(["closed", code === 1005 ? null : code]));
  }

  push(heard) {
    this.queue.push(heard);
    const waiting = this.waiting;
    this.waiting = undefined;
    waiting?.();
  }

  async next() {
    while (this.queue.length === 0) await new Promise((resolve) => (this.waiting = resolve));
    return this.queue.shift();
  }
}

const sockets = new WebSocketServer({ noServer: true });

/** Answers a WebSocket's handshake over TLS and keeps its script. */
async function websocket(socket, { script }) {
  const secure = await secured(socket);
  const http = createHttp();
  const upgrading = once(http, "upgrade");
  http.emit("connection", secure);
  const [request, upgraded, head] = await upgrading;
  let steps = script;
  const [first, ...rest] = steps;
  if (first?.[0] === "answers") {
    upgraded.end(
      `HTTP/1.1 ${first[1]} Elsewhere\r\nLocation: https://localhost/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n`,
    );
    return;
  }
  if (first?.[0] === "checks") {
    const [name, value] = [bytes(first[1]).toString().toLowerCase(), bytes(first[2]).toString()];
    if (request.headers[name] !== value) {
      upgraded.end("HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
      throw new Error(`the header ${name} was ${JSON.stringify(request.headers[name])}`);
    }
    steps = rest;
  }
  const opened = await new Promise((resolve) => sockets.handleUpgrade(request, upgraded, head, resolve));
  opened.on("error", () => {});
  const heard = new Heard(opened);
  for (const step of steps) {
    const [act, kind, numbers] = step;
    if (act === "sends") {
      opened.send(kind === "text" ? bytes(numbers).toString() : bytes(numbers), { binary: kind === "binary" });
    } else if (act === "pings") {
      opened.ping();
    } else if (act === "hears") {
      const got = JSON.stringify(await heard.next());
      const expected = JSON.stringify(step.slice(1));
      if (got !== expected) throw new Error(`it heard ${got}, not ${expected}`);
    } else if (act === "pauses") {
      await sleep(PAUSE);
    } else if (act === "closes") {
      opened.close(kind);
    }
  }
}

/** Keeps the script of the case `port` is for with `socket`, and says how that went. */
async function serve(port, socket) {
  const told = slot(port);
  let verdict = "";
  try {
    const script = await within(told.script, PATIENCE, "no script came");
    const keeping = script.kind === "socket" ? websocket(socket, script) : stream(socket, script);
    await within(keeping, PATIENCE, "the script was not kept in time");
  } catch (error) {
    verdict = String(error?.message ?? error) || "it failed";
    socket.destroy();
  }
  told.judge(verdict);
}

const open = new Set();

/** A server on `host` and `port` that hands each connection to `served`. */
async function listening(host, port, served) {
  const server = createTcp((socket) => {
    open.add(socket);
    socket.on("close", () => open.delete(socket));
    socket.on("error", () => {});
    served(socket);
  });
  await new Promise((resolve, failed) => {
    server.once("error", failed);
    server.listen(port, host, resolve);
  });
  return server;
}

// A case's script comes to the control as its body, posted to the port of its server, and is
// answered once the server kept it. A case that never connects, as one refused before it does, is
// answered too, in time, so no request of the Worker's is left waiting.
const control = createHttp(async (request, response) => {
  stirred();
  let body = "";
  for await (const part of request) body += part;
  const told = slot(Number(request.url.slice(1)));
  told.tell(JSON.parse(body));
  const verdict = await within(told.verdict, 2 * PATIENCE, "no case connected").catch((error) => error.message);
  response.end(verdict);
  stirred();
});
await new Promise((resolve) => control.listen(0, "127.0.0.1", resolve));

// Each server listens on IPv4's loopback and, where the machine has it, IPv6's, as `localhost` may
// be looked up as either.
const servers = [];
const ports = [];
for (let made = 0; made < SERVERS; made++) {
  let port;
  const served = (socket) => serve(port, socket);
  const server = await listening("127.0.0.1", 0, served);
  port = server.address().port;
  ports.push(port);
  servers.push(server);
  try {
    servers.push(await listening("::1", port, served));
  } catch {
    // No IPv6 here, or its port taken: IPv4's is enough.
  }
}

const built = execFileSync(
  "cargo",
  ["build", "--example", "workers_worker", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = built.match(/"[^"]*workers_worker\.wasm"/)[0];

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", JSON.parse(wasm)]);
  const worker = new Miniflare({
    modules: [
      { type: "ESModule", path: "worker.js", contents: WORKER },
      { type: "ESModule", path: "timers.mjs", contents: readFileSync(TIMERS, "utf8") },
      { type: "ESModule", path: "suite.js", contents: readFileSync(join(out, "suite.js"), "utf8") },
      { type: "CompiledWasm", path: "suite_bg.wasm", contents: readFileSync(join(out, "suite_bg.wasm")) },
    ],
    compatibilityDate: "2026-07-01",
    cf: false,
    // Everything the Worker reaches is on this machine, and trusted by the authority the run made.
    outboundService: {
      network: {
        allow: ["local"],
        tlsOptions: { trustedCertificates: [new X509Certificate(authority).toString()] },
      },
    },
  });
  try {
    const asked = { control: `http://127.0.0.1:${control.address().port}`, ports: ports.join(",") };
    stirred();
    const answering = worker.dispatchFetch("http://localhost/", { method: "POST", body: JSON.stringify(asked) });
    console.log(await Promise.race([answering.then((answer) => answer.text()), stuck]));
  } finally {
    await worker.dispose();
  }
} finally {
  for (const socket of open) socket.destroy();
  for (const server of servers) server.close();
  control.closeAllConnections();
  control.close();
  rmSync(out, { recursive: true });
}
