// How a script that `lunarlight_testkit::conforms_in_node!` runs starts a host as a
// process of its own: on a port nothing else is handed, and again on another where
// the host ended before it answered.
import { randomInt } from "node:crypto";
import { createServer } from "node:net";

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
    // `ended` settles and never rejects, so nothing of it is left to catch.
    void ended.then(() => (over = true));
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
