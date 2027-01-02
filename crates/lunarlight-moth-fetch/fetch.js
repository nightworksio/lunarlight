// The module in front of an application served by lunarlight-moth-fetch: the
// application's glue, as `wasm-bindgen --target web --out-name app` writes it,
// once instantiated, served with the ports handed in. It imports nothing, so a
// Worker, Deno, Node and Bun each load it as it is.
//
// `host(app, ports)` is an application: `app` the glue's exports, `ports` the
// object of ports it is built with. It is called once for each set of ports, and what
// it answers kept, as each call is an application of its own. Each event is handed on with
// `given`, what the runtime has beside it: `waitUntil(promise)`, which keeps it
// going until the work after an answer is done, `wake(job, at)`, where a job an
// answer or a job woke is left, and `client`, who sent the request. Where `wake`
// answers a promise, the event is answered once it settled.
//
// Two more members of `ports` say how a runtime that does more than Fetch asks
// serves it: `packs: true`, where it packs what it sends by the client's
// `Accept-Encoding` itself, and `pipe(length)`, a pipe of `{ writable, readable }`
// that sends a body of `length` bytes with that `Content-Length`, where it sends a
// stream of no length of its own in chunks.

// Where nothing waits for the work after an answer, as a process that goes on
// needs nothing to, the work runs by itself, and what it threw is written.
export const logged = (work) => {
  work.catch((error) => console.error("lunarlight-moth-fetch: the work after an answer threw", error));
};

// Whether this is a Worker of Cloudflare, by what it alone has. It cuts a request whose
// client hung up, unless something of it was handed to `waitUntil`; a process does not.
const cuts = () => "WebSocketPair" in globalThis;

// What is told of work that is to go on where its client hangs up and that no
// `waitUntil` was handed in for: an error the first time, where the runtime cuts it.
const unwaiting = () => {
  let told = false;
  return () => {
    if (told || !cuts()) return;
    told = true;
    console.error(
      "lunarlight-moth-fetch: work that is to be finished where its client hangs up is cut there, and its key held, as no `waitUntil` is handed in: hand in `waitUntil: (work) => ctx.waitUntil(work)` with each request",
    );
  };
};

// What `event` answers, handed `given`, with a `waitUntil` that writes what the work
// threw where it has none, and then `unwaited`, which is told of work that is to last.
//
// A job it leaves with `wake` is kept before the answer is sent, so that a client that
// was answered has its job run. One that could not be kept is written, and the event
// answered all the same, as what it did is done. One that work left after the answer
// wakes is kept within `waitUntil`. A `wake` that throws as it is called leaves the job
// to the application's host, which waits for its instant itself.
const handed = async (event, unwaited, given = {}) => {
  const keeping = [];
  const waiting = given.waitUntil ? { ...given } : { ...given, waitUntil: logged, unwaited };
  const wake = (job, at) => {
    const left = Promise.resolve(given.wake(job, at));
    const kept = left.catch((error) => console.error(`lunarlight-moth-fetch: the job \`${job}\` could not be left to run later`, error));
    keeping.push(kept);
    waiting.waitUntil(kept);
  };
  const answer = await event({ ...waiting, wake: given.wake && wake });
  await Promise.all(keeping);
  return answer;
};

// An application of the glue `app`, built with `ports` by the first event it is
// handed, and started once for every event after.
export const host = (app, ports) => {
  const moth = new app.Moth(ports);
  const unwaited = unwaiting();
  return {
    // The answer to `request`, a `Request` of Fetch. Work of it that is to go on where
    // its client hangs up is handed to `waitUntil` before it begins, and no other.
    fetch: (request, given) => handed((given) => moth.fetch(request, given), unwaited, given),
    // The job `job` run for the instant `at`, in milliseconds since the epoch, or
    // for now.
    run: (job, at, given) => handed((given) => moth.run(job, at, given), undefined, given),
    // Each job, `{ name, every }`, `every` its period in milliseconds where it
    // has one.
    jobs: () => moth.jobs(),
    // The job due first after `after`, or after now: `{ name, at }`, or nothing.
    next: (after) => moth.next(after),
    // What the host keeps to: `{ body, connections, read, held }`.
    limits: () => moth.limits(),
  };
};

// The longest `setTimeout` waits at once; a longer wait is made of several.
const LONGEST = 2 ** 31 - 1;

// Runs each job of `served` at each of its instants, by `setTimeout`, until the
// function it answers is called: for Deno, Node and Bun, which keep a process
// running. What a run threw is written, and the next is waited for all the
// same. A Worker has its `scheduled` call `run` instead.
export const every = (served, given) => {
  let timer;
  let stopped = false;
  const next = async (after) => {
    if (stopped) return;
    const due = await served.next(after);
    if (stopped || !due) return;
    const wait = () => {
      const left = due.at - Date.now();
      if (left > 0) {
        timer = setTimeout(wait, Math.min(left, LONGEST));
        return;
      }
      served
        .run(due.name, due.at, given)
        .catch((error) => console.error(`lunarlight-moth-fetch: the job \`${due.name}\` threw`, error))
        .finally(() => next(due.at));
    };
    wait();
  };
  next(undefined).catch((error) => console.error("lunarlight-moth-fetch: the jobs could not be read", error));
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
};
