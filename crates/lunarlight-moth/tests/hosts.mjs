// The shared suite every host of Moth is held to: the cases of vectors/moth/hosts/,
// each a list of requests sent in turn to the application of
// `lunarlight_moth::conformance`, and the answers each must have. The test host
// answers them in the crate's own tests (tests/vectors.rs); each real host's script
// serves that application, hands `conform` a way to send it a request, and prints
// what `conform` answers.
//
// A request is `{ method, path, headers, body }`, its headers as `[name, value]`, with
// a `Host` of `localhost` where the case names none. What is sent answers `{ status,
// headers, body }`, its headers as `[name, value]` in the order they came, and its body
// as text. An answer is read as tests/vectors.rs reads it: its status, each header
// named `access-control-…`, `vary`, `allow` or `content-type`, the values of one name
// joined by `, `, the kind of its problem document or else its body, and whether a
// `Retry-After` says how many whole seconds to wait.
import { randomInt } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { request as asked } from "node:http";
import { createServer } from "node:net";
import { join } from "node:path";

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
const written = ({ method, path, headers = [], body = "" }) => {
  const named = headers.some(([name]) => name.toLowerCase() === "host");
  return { method, path, headers: named ? headers : [["host", "localhost"], ...headers], body };
};

// What the suite reads of an answer.
export const read = ({ status, headers, body }) => {
  const kept = new Map();
  for (const [name, value] of headers) {
    const lower = name.toLowerCase();
    if (lower.startsWith("access-control-") || ["vary", "allow", "content-type"].includes(lower)) {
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
  } else {
    answer.body = body;
  }
  const waits = headers.filter(([name]) => name.toLowerCase() === "retry-after").map(([, value]) => value);
  if (waits.length > 0) answer.waits = waits.length === 1 && /^[0-9]+$/.test(waits[0]) && Number(waits[0]) > 0;
  return answer;
};

// A value written with its members in order, so two are compared as JSON is.
const canonical = (value) =>
  JSON.stringify(value, (_, held) =>
    held && typeof held === "object" && !Array.isArray(held)
      ? Object.fromEntries(Object.entries(held).sort(([a], [b]) => (a < b ? -1 : 1)))
      : held,
  );

// Asks the host each case through `send`, and answers each way an answer was not
// the one its case expects, by the case and the request: none where it conforms.
export const conform = async (send) => {
  const failures = [];
  for (const { case: name, input, expect } of cases()) {
    for (const [place, exchange] of input.exchanges.entries()) {
      const wanted = expect.ok[place];
      let got;
      try {
        got = read(await send(written(exchange)));
      } catch (error) {
        got = `no answer: ${error}`;
      }
      if (canonical(got) !== canonical(wanted)) {
        failures.push(`${name}, request ${place + 1}: ${canonical(got)}, not ${canonical(wanted)}`);
      }
    }
  }
  return failures;
};

// A way to send a request over HTTP/1.1 to `port` of `address`, with exactly the
// headers it names, its Host among them, and a Content-Length where it has a body.
// Each request is sent on a connection of its own: a host that refuses a body
// before it reads it, as one too large is refused, may close the connection, and
// Node's agent would send the next request on it and be answered by a reset.
export const overHttp =
  (port, address = "127.0.0.1") =>
  ({ method, path, headers, body }) =>
    new Promise((answered, failed) => {
      const sent = [...headers];
      if (body.length > 0) sent.push(["content-length", String(Buffer.byteLength(body))]);
      const outgoing = asked({ host: address, port, method, path, headers: sent, setHost: false, agent: false }, (incoming) => {
        const chunks = [];
        incoming.on("data", (chunk) => chunks.push(chunk));
        incoming.on("error", failed);
        incoming.on("end", () => {
          const pairs = [];
          for (let at = 0; at < incoming.rawHeaders.length; at += 2) {
            pairs.push([incoming.rawHeaders[at], incoming.rawHeaders[at + 1]]);
          }
          answered({ status: incoming.statusCode, headers: pairs, body: Buffer.concat(chunks).toString("utf8") });
        });
      });
      outgoing.on("error", failed);
      outgoing.end(body);
    });

// The request each host is first asked, and what `send` answers it.
export const hello = (send) => send(written({ method: "GET", path: "/hello" }));

// Asks `send` for `GET /hello` until the host answers, a minute at most: no host says
// it listens in a way that is the same in every version.
export const listening = async (send, gone = new Promise(() => {})) => {
  const asking = (async () => {
    for (let tried = 0; tried < 300; tried++) {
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

// The ports a host is told to listen on: 16384 to 32767, below the ones a kernel
// hands a socket that asks for any port, which start at 32768 on Linux and at 49152
// on macOS. A port is named to a host before the host binds it, and a host may take
// seconds to bind: a port of the kernel's own choosing could in that time be handed
// to any socket of the machine, a listener that answers HTTP among them, which the
// script would then take for its host.
const FIRST_PORT = 16384;
const PORTS = 16384;

// How often a host is started before the script gives up on it.
const STARTS = 5;

// A port of those ports that nothing listens on now, drawn at random, so that two
// scripts that start hosts at once seldom draw the same one.
export const freePort = async () => {
  let refused;
  for (let tried = 0; tried < 100; tried++) {
    const port = FIRST_PORT + randomInt(PORTS);
    refused = await new Promise((bound) => {
      const probe = createServer();
      probe.on("error", bound);
      probe.listen(port, "127.0.0.1", () => probe.close(() => bound()));
    });
    if (refused === undefined) return port;
  }
  throw new Error(`no port was free in 100 tries: ${refused}`);
};

// A start that lost its port: the host ended before it answered, or did not start.
export class Lost extends Error {}

// What `start` answers for a free port. Where it throws a `Lost`, another port is
// drawn and it is asked again, five times at most; then, and where it throws
// anything else, the script fails, a `Lost` of each start told with its port.
export const onFreePort = async (start) => {
  const lost = [];
  for (let tried = 0; tried < STARTS; tried++) {
    const port = await freePort();
    try {
      return await start(port);
    } catch (error) {
      if (!(error instanceof Lost)) throw error;
      lost.push(`on ${port}, ${error.message}`);
    }
  }
  throw new Error(`no host started in ${STARTS} starts: ${lost.join("; ")}`);
};

// Starts a host as a process of its own and waits until it answers.
//
// `begin(port)` spawns the host, told to listen on `port` of 127.0.0.1, and answers
// its process. `ask(port)` asks the host its first request, and throws while nothing
// answers; it is asked until it answers, a minute at most.
//
// A host that ends before it has answered lost its port to another socket, or could
// not start at all: no host says which in a way that is the same in every version,
// so it is started again on another port, `onFreePort` says how often. What it wrote
// to its standard error each time is the script's to show. An answer that comes
// when the host has already ended is another listener's, and counts as none. A
// process that cannot be spawned, and a host that runs and does not answer within
// the minute, fail the script at once; the latter is killed first.
//
// Answers `{ port, host, first, gone }`: the port, the process, the first answer,
// and a promise that never resolves and rejects when the host ends from then on,
// which is a failure of the host's and is not started again. The script kills the
// host when it is done.
export const started = (begin, ask) =>
  onFreePort(async (port) => {
    const host = begin(port);
    // How the host ends, whenever it does.
    const ended = new Promise((settled) => {
      host.on("error", (error) => settled({ error }));
      host.on("exit", (code, signal) => settled({ ended: `the host ended with ${code ?? signal}` }));
    });
    let over = false;
    ended.then(() => (over = true));
    const asking = (async () => {
      for (let tried = 0; tried < 300 && !over; tried++) {
        try {
          return { first: await ask(port) };
        } catch {
          await new Promise((waited) => setTimeout(waited, 200));
        }
      }
      return {};
    })();
    const answered = await Promise.race([asking, ended]);
    if (over || "ended" in answered || "error" in answered) {
      const end = await ended;
      throw end.error ?? new Lost(end.ended);
    }
    if (!("first" in answered)) {
      host.kill();
      await ended;
      throw new Error("the host did not answer within a minute");
    }
    const gone = ended.then((end) => {
      throw end.error ?? new Error(end.ended);
    });
    // A script that awaits something else when the host ends, or kills it when it is
    // done, is not ended by a rejection nothing listens for.
    gone.catch(() => {});
    return { port, host, first: answered.first, gone };
  });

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
