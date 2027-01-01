// The shared suite every host of Moth is held to: the cases of vectors/moth/hosts/,
// each a list of requests sent in turn to the application of
// `lunarlight_moth::conformance`, and the answers each must have. The test host
// answers them in the crate's own tests (tests/vectors.rs); each real host's script
// serves that application, hands `conform` a way to send it a request, and prints
// what `conform` answers.
//
// A request is `{ method, path, headers, body }`, its headers as `[name, value]`, with
// a `Host` of `localhost` where the case names none, and its body a text, or a `Buffer`
// where the case writes `bytes` in base64. What is sent answers `{ status, headers, body,
// raw }`, its headers as `[name, value]` in the order they came, and its body as text,
// read out of gzip where it was packed, and as the `Buffer` that text was read of: a body
// that is no text is compared by those, in base64. An answer is read as tests/vectors.rs
// reads it: its status, each header named `access-control-…`, `vary`, `allow` or
// `content-type`, and each its request `reads`, the values of one name joined by `, `,
// the kind of its problem document or else its body, and whether a `Retry-After` says
// how many whole seconds to wait. The nonce a page's policy names is written `drawn`,
// there and in its body.
//
// A host of another repository is held to it too: its own script imports this file from
// the checkout of this repository its build has, at the path
// `lunarlight_moth::conformance::SUITE` names. What it finds here is every export of
// this file; the cases are read from the same checkout.
import { isUtf8 } from "node:buffer";
import { createHash, randomBytes } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { request as asked } from "node:http";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";

// Where the cases are.
const CASES = join(import.meta.dirname, "..", "..", "..", "vectors", "moth", "hosts");

// The words a script prints where every case was answered as it expects, which
// `lunarlight_testkit::conforms_in_node!` reads.
export const CONFORMS = "it conforms";

// Each case's name and what it holds, by the name of its file.
const cases = () =>
  readdirSync(CASES, { recursive: true })
    .filter((path) => path.endsWith(".json"))
    .sort()
    .map((path) => JSON.parse(readFileSync(join(CASES, path), "utf8")));

// The request a case writes, with its Host where it names none.
const written = ({ method, path, headers = [], body = "", bytes }) => {
  const named = headers.some(([name]) => name.toLowerCase() === "host");
  const sent = bytes === undefined ? body : Buffer.from(bytes, "base64");
  return { method, path, headers: named ? headers : [["host", "localhost"], ...headers], body: sent };
};

// The nonce a policy names: sixteen bytes in base64.
const NONCE = /'nonce-([A-Za-z0-9+/]{22}==)'/;

// What the suite reads of an answer, and of the headers `reads` names beside.
export const read = ({ status, headers, body, raw }, reads = []) => {
  const kept = new Map();
  for (const [name, value] of headers) {
    const lower = name.toLowerCase();
    if (lower.startsWith("access-control-") || ["vary", "allow", "content-type", ...reads].includes(lower)) {
      kept.set(lower, [...(kept.get(lower) ?? []), value]);
    }
  }
  const answer = {
    status,
    headers: Object.fromEntries([...kept].sort(([a], [b]) => (a < b ? -1 : 1)).map(([name, values]) => [name, values.join(", ")])),
  };
  if (kept.get("content-type")?.join(", ") === "application/problem+json") {
    try {
      answer.kind = JSON.parse(body).kind;
    } catch {
      answer.kind = `no problem document: ${body}`;
    }
  } else if (raw !== undefined && !isUtf8(raw)) {
    answer.bytes = raw.toString("base64");
  } else {
    answer.body = body;
  }
  const waits = headers.filter(([name]) => name.toLowerCase() === "retry-after").map(([, value]) => value);
  if (waits.length > 0) answer.waits = waits.length === 1 && /^[0-9]+$/.test(waits[0]) && Number(waits[0]) > 0;
  const nonce = answer.headers["content-security-policy"]?.match(NONCE)?.[1];
  return nonce === undefined ? answer : JSON.parse(JSON.stringify(answer).replaceAll(nonce, "drawn"));
};

// A value written with its members in order, so two are compared as JSON is.
const canonical = (value) =>
  JSON.stringify(value, (_, held) =>
    held && typeof held === "object" && !Array.isArray(held)
      ? Object.fromEntries(Object.entries(held).sort(([a], [b]) => (a < b ? -1 : 1)))
      : held,
  );

// How long a host has to answer a request whole, in milliseconds: many times what the
// slowest case takes on a machine that is busy.
export const ANSWERED = 30_000;

// Gives `outgoing` up once that time is over, and tells `failed` so, by an error of the
// name that `AbortSignal.timeout` gives its own. It keeps no script running that has
// nothing else to wait for.
export const bounded = (outgoing, failed) =>
  setTimeout(() => {
    failed(new DOMException(`no answer within ${ANSWERED / 1000} seconds`, "TimeoutError"));
    outgoing.destroy();
  }, ANSWERED).unref();

// Asks the host each case through `send`, and answers each way an answer was not
// the one its case expects, by the case and the request: none where it conforms.
//
// A case says what it `needs` of a host, and a host that lacks it is not asked:
// - `unwinding`: one whose instance ends with a panic does not `unwind`, and its platform
//   answers in its place;
// - `packing`: one whose platform packs its answers has the application pack none;
// - `streaming`: one that hands a request over whole, or sends an answer whole, starts
//   no application that reads or writes either piece by piece;
// - `holding`: one that lets go of each request once it is answered serves no application
//   that holds a stream of events or a socket open, and passes `holds` as `false`;
// - `files`: one whose application is given no files serves no directory of them;
// - `client`: one that is told no client's address puts none beside a request, and
//   passes `clients` as `false`; it alone is asked the cases that need `no-client`,
//   which say what such a host answers in their place;
// - `leaving`: one whose write waits for its client in the platform, or that sends an
//   answer whole, leaves no client by itself, and passes `leave` as `false`.
// What such a host does is in its own documentation. Every other host passes in `leave`
// a way to ask it as a client that takes nothing, which `leaving` makes.
export const conform = async (send, { unwinds = true, packs = true, streams = true, holds = true, files = true, clients = true, leave } = {}) => {
  const has = {
    unwinding: unwinds,
    packing: packs,
    streaming: streams,
    holding: holds,
    files,
    client: clients,
    "no-client": !clients,
    leaving: leave !== false,
  };
  const failures = [];
  for (const { case: name, input, expect } of cases()) {
    const { needs } = input;
    if (needs !== undefined && !Object.hasOwn(has, needs)) failures.push(`${name}: needs ${needs}`);
    if (needs !== undefined && !has[needs]) continue;
    for (const [place, exchange] of input.exchanges.entries()) {
      const wanted = expect.ok[place];
      let got;
      try {
        const answer = await (exchange.untaken ? leave : send)(written(exchange));
        got = read(answer, exchange.reads);
        if (exchange.untaken) got.left = answer.left;
      } catch (error) {
        // A host that is silent once is held by a request it cannot end, so it is asked
        // nothing after it: each question more would wait as long.
        if (error.name === "TimeoutError") return [...failures, `${name}, request ${place + 1}: ${error.message}`];
        got = `no answer: ${error}`;
      }
      if (canonical(got) !== canonical(wanted)) {
        failures.push(`${name}, request ${place + 1}: ${canonical(got)}, not ${canonical(wanted)}`);
      }
    }
  }
  return failures;
};

// A body sent under `coding` as `bytes`, read out of gzip where that is what it says: its
// text, and the bytes that is of.
export const told = (coding, bytes) => {
  const raw = coding === "gzip" && bytes.length > 0 ? gunzipSync(bytes) : bytes;
  return { body: raw.toString("utf8"), raw };
};

// The headers of an answer, as `[name, value]` in the order they came.
const pairs = ({ rawHeaders }) => rawHeaders.flatMap((name, at) => (at % 2 === 0 ? [[name, rawHeaders[at + 1]]] : []));

// A way to send a request over HTTP/1.1 to `port` of `address`, with exactly the
// headers it names, its Host among them, and a Content-Length where it has a body and
// names no Transfer-Encoding, as one sent in chunks does.
// Each request is sent on a connection of its own: a host that refuses a body
// before it reads it, as one too large is refused, may close the connection, and
// Node's agent would send the next request on it and be answered by a reset.
export const overHttp =
  (port, address = "127.0.0.1") =>
  ({ method, path, headers, body }) =>
    new Promise((answered, failed) => {
      const sent = [...headers];
      const chunked = headers.some(([name]) => name.toLowerCase() === "transfer-encoding");
      if (body.length > 0 && !chunked) sent.push(["content-length", String(Buffer.byteLength(body))]);
      const outgoing = asked({ host: address, port, method, path, headers: sent, setHost: false, agent: false }, (incoming) => {
        const chunks = [];
        incoming.on("data", (chunk) => chunks.push(chunk));
        incoming.on("error", failed);
        incoming.on("end", () => {
          answered({
            status: incoming.statusCode,
            headers: pairs(incoming),
            ...told(incoming.headers["content-encoding"], Buffer.concat(chunks)),
          });
        });
      });
      outgoing.on("error", failed);
      outgoing.end(body);
      bounded(outgoing, failed);
    });

// What a server joins to a client's key before it hashes it (RFC 6455, section 1.3).
const ACCEPTED = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

// A frame of `opcode` with `payload`, of 125 bytes at most, masked as a client masks one.
const framed = (opcode, payload) => {
  const mask = randomBytes(4);
  const masked = payload.map((byte, at) => byte ^ mask[at % 4]);
  return Buffer.concat([Buffer.from([0x80 | opcode, 0x80 | payload.length]), mask, masked]);
};

// Opens the WebSocket of `/talk` at `port` of `address`, says a word, hears it said back,
// closes it and hears that closed in turn: each way one was not so, and none where each
// was. It is asked of every host that holds a socket. It speaks the frames itself, as
// Node's own client names the port in its Host, and the application listens at 80 alone.
export const talking = (port, address = "127.0.0.1") =>
  new Promise((answered) => {
    const key = randomBytes(16).toString("base64");
    const headers = [
      ["host", "localhost"],
      ["connection", "Upgrade"],
      ["upgrade", "websocket"],
      ["sec-websocket-version", "13"],
      ["sec-websocket-key", key],
    ];
    const done = Buffer.from([0x03, 0xe8]);
    const wanted = Buffer.concat([Buffer.from([0x81, 2]), Buffer.from("hi"), Buffer.from([0x88, 2]), done]);
    const failed = (why) => answered([`/talk: ${why}`]);
    const outgoing = asked({ host: address, port, path: "/talk", headers, setHost: false, agent: false });
    const late = bounded(outgoing, (error) => failed(error.message));
    outgoing.on("error", failed);
    outgoing.on("response", ({ statusCode }) => {
      outgoing.destroy();
      failed(`${statusCode}, not 101`);
    });
    outgoing.on("upgrade", (incoming, socket, head) => {
      const accept = createHash("sha1").update(key + ACCEPTED).digest("base64");
      let heard = Buffer.alloc(0);
      let closing = false;
      const ended = (failures) => {
        clearTimeout(late);
        socket.destroy();
        answered(failures);
      };
      const took = (part) => {
        heard = Buffer.concat([heard, part]);
        if (!closing && heard.length >= 4) {
          closing = true;
          socket.write(framed(0x8, done));
        }
        if (heard.length < wanted.length) return;
        ended(heard.equals(wanted) ? [] : [`/talk: heard ${heard.toString("hex")}, not ${wanted.toString("hex")}`]);
      };
      if (incoming.headers["sec-websocket-accept"] !== accept) {
        ended(["/talk: the handshake is answered with another key's digest"]);
        return;
      }
      socket.on("error", (error) => ended([`/talk: ${error}`]));
      socket.on("close", () => ended([`/talk: closed having said ${heard.toString("hex")}`]));
      socket.on("data", took);
      socket.write(framed(0x1, Buffer.from("hi")));
      took(head);
    });
    outgoing.end();
  });

// What a line of each host's log says of an answer that was not sent whole.
const BROKE_OFF = "the answer broke off";

// When an answer that nobody takes is left, in milliseconds from its head: at the time
// the application gives one, `WRITTEN_WITHIN`, which is five seconds, with a second for
// clocks that do not agree and fifteen for a machine that is busy.
const LEFT = { least: 4_000, most: 20_000 };

const waited = (time) => new Promise((done) => setTimeout(done, time));

// The same, which keeps no script running that has nothing else to wait for.
const over = (time) => new Promise((done) => setTimeout(done, time).unref());

// A way to send a request to `port` of `address` as a client that takes the head of its
// answer and nothing of its body. `log` answers what the host has logged so far.
//
// The host says in its log that it left while the client still reads nothing, which no
// client can see: what it was sent is held between the two. Then the client reads, and
// is to see that its answer is not whole. `left` is whether both were so, the first in
// its time, and else what was not.
export const leaving =
  (port, log, address = "127.0.0.1") =>
  async ({ method, path, headers }) => {
    const before = log().length;
    const incoming = await new Promise((answered, failed) => {
      const outgoing = asked({ host: address, port, method, path, headers, setHost: false, agent: false }, (incoming) => {
        clearTimeout(late);
        answered(incoming);
      });
      const late = bounded(outgoing, failed);
      outgoing.on("error", failed);
      outgoing.end();
    });
    // An answer that breaks off is an error of its own, which is what is looked for.
    incoming.on("error", () => {});
    const began = Date.now();
    const said = () => log().slice(before).includes(BROKE_OFF);
    while (!said() && Date.now() - began < LEFT.most) await waited(100);
    const after = Date.now() - began;
    const left = said() && after >= LEFT.least;
    const ended = new Promise((read) => {
      incoming.on("end", () => read("whole"));
      incoming.on("close", () => read("broken off"));
    });
    incoming.resume();
    const how = await Promise.race([ended, over(LEFT.most).then(() => "under way")]);
    incoming.destroy();
    const kept = left && how === "broken off";
    return {
      status: incoming.statusCode,
      headers: pairs(incoming),
      body: "",
      left: kept || `${left ? "left" : "not left"} after ${after} ms, and ${how}`,
    };
  };

// The request each host is first asked, and what `send` answers it.
export const hello = (send) => send(written({ method: "GET", path: "/hello" }));

// Asks `send` for `GET /hello` until the host answers, a minute at most: no host says
// it listens in a way that is the same in every version.
export const listening = async (send, gone = new Promise(() => {})) => {
  const asking = (async () => {
    const began = Date.now();
    while (Date.now() - began < 60_000) {
      try {
        return await hello(send);
      } catch {
        await new Promise((waited) => setTimeout(waited, 200));
      }
    }
    throw new Error("the host did not answer within a minute");
  })();
  return Promise.race([asking, gone]);
};

// What `child` has written so far, to its output and to its error: each is passed on to
// this script's error as it comes.
export const heard = (child) => {
  let said = "";
  for (const stream of [child.stdout, child.stderr]) {
    stream.on("data", (chunk) => {
      said += chunk;
      process.stderr.write(chunk);
    });
  }
  return () => said;
};

// Asks the host for the route that panics through `send`, and answers each way what the
// panic said is no line of its `log`, without the password it quotes: none where it is.
export const panicked = async (send, log) => {
  await send(written({ method: "GET", path: "/panicking" })).catch(() => undefined);
  for (let tried = 0; tried < 50 && !log().includes("a panic at "); tried++) {
    await new Promise((waited) => setTimeout(waited, 100));
  }
  const failures = [];
  if (!log().includes("a panic at ")) failures.push(`a panic is no line of the log: ${log()}`);
  if (log().includes("hunter2")) failures.push("the log holds the password a panic quotes");
  return failures;
};

// Asks the host through `send` to leave a piece of work that panics, and answers each
// way it did not end alone: none where the piece was told so, and its place, the only
// one, takes another. It is asked of every host whose process unwinds.
export const panickedLater = async (send) => {
  const asked = async (method, path) => {
    const { status, body } = await send(written({ method, path }));
    return `${status} ${body}`;
  };
  const left = await asked("POST", "/later/panicked");
  if (left !== "200 left") return [`/later/panicked: ${left}, not 200 left`];
  let told = "";
  for (let tried = 0; tried < LOOK.most && told !== "200 panicked"; tried++) {
    await waited(LOOK.every);
    told = await asked("GET", "/later/told");
  }
  if (told !== "200 panicked") return [`/later/told: ${told}, not 200 panicked`];
  const next = await asked("POST", "/later");
  return next === "200 left" ? [] : [`/later after a panic: ${next}, not 200 left`];
};

// How often a job that was woken is looked for in a log, and how many times.
const LOOK = { every: 100, most: 50 };

// Wakes the jobs of `lunarlight_moth::conformance::waking` through `send`, and answers
// each way a job did not run as its host is to run it, by its `log`: none where each ran
// at its instant, the one a job woke in its turn after it, and then the work after it.
//
// It is asked of every host that runs a job an answer wakes at its instant. One that
// waits for no instant past its answer is not asked, and its documentation says so; nor
// is one that leaves the job to its platform's next trigger.
export const waking = async (send, log) => [
  ...(await woken(send, log, "/wake", ["ticked", "after the tick"])),
  ...(await woken(send, log, "/wake/chime", ["chimed", "ticked", "after the tick"])),
];

// The same of the job that work a handler left wakes, once it is done.
export const wakingLeft = (send, log) => woken(send, log, "/wake/left", ["ticked", "after the tick"]);

// Asks `path` to wake its job soon, and answers each way `log` does not say each of
// `said` in turn, or says the first before that instant.
const woken = async (send, log, path, said) => {
  const before = log().length;
  const at = Date.now() + 200;
  const answer = await send(written({ method: "POST", path: `${path}?at=${at}` }));
  if (answer.status !== 200 || answer.body !== "woken") {
    return [`${path}: ${answer.status} ${answer.body}, not 200 woken`];
  }
  const failures = [];
  let from = 0;
  for (const [place, words] of said.entries()) {
    const found = () => log().slice(before).indexOf(words, from);
    for (let tried = 0; tried < LOOK.most && found() < 0; tried++) await waited(LOOK.every);
    if (found() < 0) {
      return [...failures, `${path}: line ${place + 1} of what follows, \`${words}\`, is not written`];
    }
    if (place === 0 && Date.now() < at) failures.push(`${path}: the job ran before its instant`);
    from = found() + words.length;
  }
  return failures;
};

// How a host is started on a port of its own, and again where it lost the port: the
// scripts of other hosts start theirs the same way, so it is the test kit's.
export { freePort, Lost, onFreePort, started } from "../../lunarlight-testkit/node/ports.mjs";

// Prints that the host conforms, or each failure, and sets the exit code of the
// script that asked.
export const said = (failures) => {
  if (failures.length === 0) {
    console.log(CONFORMS);
  } else {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
};
