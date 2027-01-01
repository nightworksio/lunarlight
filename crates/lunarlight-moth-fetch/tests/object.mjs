// object.js, over a storage and an application that stand in for the platform's and the
// module's: what its alarm is set for as jobs are woken, and what is run as it fires,
// fails, or finds the object let go of in between; and what fetch.js does with a `wake`
// that answers a promise. It needs Node alone. Prints that it conforms, or each thing
// that was not as it is to be.
import { said } from "../../lunarlight-moth/tests/hosts.mjs";
import { host } from "../fetch.js";
import { object, waker } from "../object.js";

const failures = [];
const check = (what, held) => {
  if (!held) failures.push(what);
};
const holds = (what, found, part) => check(`${what}: ${found}, without ${part}`, String(found).includes(part));
// What `promise` is refused with, or that it was not.
const refusal = (promise) =>
  promise.then(
    () => "it was not refused",
    (error) => error.message,
  );
const same = (what, found, expected) => {
  const [left, right] = [JSON.stringify(found), JSON.stringify(expected)];
  check(`${what}: ${left}, not ${right}`, left === right);
};

// The time, which moves as the test says.
let now = 1_800_000_000_000;
Date.now = () => now;

// What is written to the console, for the lines of what failed.
const lines = [];
const { error } = console;
console.error = (...parts) => lines.push(parts.map(String).join(" "));

// An object's storage, its keys in order, which outlives the object: what a transaction
// that throws wrote is not there. `broken` has each fail.
class Storage {
  entries = new Map();
  alarm = null;
  broken = false;

  async list({ prefix = "", start = "", end, limit = Infinity }) {
    if (this.broken) throw new Error("the storage is down");
    const within = (key) => key.startsWith(prefix) && key >= start && (end === undefined || key < end);
    const found = [...this.entries].filter(([key]) => within(key)).sort(([one], [other]) => (one < other ? -1 : 1));
    return new Map(structuredClone(found.slice(0, limit)));
  }

  async getAlarm() {
    return this.alarm;
  }

  async setAlarm(at) {
    this.alarm = at;
  }

  async transaction(closure) {
    if (this.broken) throw new Error("the storage is down");
    const before = [new Map(this.entries), this.alarm];
    try {
      return await closure({
        list: (options) => this.list(options),
        put: async (key, value) => void this.entries.set(key, structuredClone(value)),
        delete: async (key) => this.entries.delete(key),
        getAlarm: () => this.getAlarm(),
        setAlarm: (at) => this.setAlarm(at),
        deleteAlarm: () => this.setAlarm(null),
      });
    } catch (error) {
      [this.entries, this.alarm] = before;
      throw error;
    }
  }
}

// The runtime's class of an object.
class DurableObject {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
  }
}

// The application: it notes each run, and does with it what `does` says for its job;
// it answers a request by waking what the request names.
const ran = [];
const does = {};
const app = {
  Moth: class {
    constructor(ports) {
      this.ports = ports;
    }

    async run(job, at, given) {
      ran.push([job, at]);
      await does[job]?.(given, this.ports);
      given.waitUntil(Promise.resolve());
    }

    async fetch(request, given) {
      const url = new URL(request.url);
      given.wake?.(url.pathname.slice(1), Number(url.searchParams.get("at")));
      return new Response(this.ports.name);
    }
  },
};

// The class under test, and an object of it over `storage`, made again each time it was
// let go of.
const portsOf = (env, ctx) => ({ name: env.NAME, storage: ctx.storage });
const Woken = object(DurableObject, app, portsOf);
const waited = [];
const made = (storage) => new Woken({ storage, waitUntil: (work) => waited.push(work) }, { NAME: "notes" });

// The alarm of `storage` fired on `kept` as the platform does: once its instant came,
// and cleared as its work begins.
let answered;
const fired = async (storage, kept, info = { retryCount: 0 }) => {
  check(`an alarm is fired at its instant, ${storage.alarm}, not at ${now}`, storage.alarm !== null && storage.alarm <= now);
  storage.alarm = null;
  ran.length = 0;
  answered = await kept.alarm(info);
  return structuredClone(ran);
};

// Two wakes, the later left first: the alarm is the earlier's, and each runs at its own.
{
  const storage = new Storage();
  const kept = made(storage);
  await kept.wake("late", now + 5_000);
  same("the alarm of one wake", storage.alarm, now + 5_000);
  await kept.wake("soon", now + 1_000.5);
  same("the alarm of two is the earlier's, rounded up", storage.alarm, now + 1_001);
  await kept.wake("last", now + 9_000);
  same("a later wake moves no alarm", storage.alarm, now + 1_001);
  const began = now;
  now = began + 1_001;
  same("the earlier runs first", await fired(storage, kept), [["soon", began + 1_001]]);
  same("the work after a job is waited for", waited.length, 1);
  same("the alarm is then the later's", storage.alarm, began + 5_000);
  now = began + 9_500;
  const both = [["late", began + 5_000], ["last", began + 9_000]];
  same("each that is due runs, the earlier first", await fired(storage, kept), both);
  same("nothing is kept once each ran", [storage.entries.size, storage.alarm], [0, null]);
}

// A wake in the past is run at once, for the instant it was left at.
{
  const storage = new Storage();
  const kept = made(storage);
  await kept.wake("passed", now - 60_000);
  same("the alarm of an instant that passed", storage.alarm, now + 1);
  now += 1;
  same("one that passed runs for its instant", await fired(storage, kept), [["passed", now - 60_001]]);
}

// Two wakes of one job for one instant are one, and those that came are one run, for
// the last.
{
  const storage = new Storage();
  const kept = made(storage);
  const began = now;
  await kept.wake("tick", began + 10);
  await kept.wake("tick", began + 10);
  same("one job for one instant is kept once", storage.entries.size, 1);
  await kept.wake("tick", began + 30);
  await kept.wake("tick", began + 20);
  await kept.wake("tick", began + 99);
  now += 50;
  same("those that came are one run", await fired(storage, kept), [["tick", began + 30]]);
  same("one still to come is kept", [storage.entries.size, storage.alarm], [1, began + 99]);
}

// A job that fails is run again after waits that double, six times, and holds no other
// back.
{
  const storage = new Storage();
  const kept = made(storage);
  const at = now;
  does.fails = async () => {
    now += 100;
    throw new Error("it failed");
  };
  await kept.wake("fails", at);
  await kept.wake("other", at + 1);
  now += 1;
  same("a job that failed holds no other back", await fired(storage, kept), [["fails", at], ["other", at + 1]]);
  check(`the failure is said: ${lines.at(-1)}`, lines.at(-1).includes("the job `fails`, which was woken, failed, and is run again in 2 s"));
  const told = [["fails", at, true], ["other", at + 1, false]].map(([job, at, failed]) => ({ job, at, failed }));
  same("what the alarm did", answered, { ran: told, next: storage.alarm });
  const waits = [];
  for (let tried = 0; storage.alarm !== null && tried < 10; tried += 1) {
    waits.push(storage.alarm - now);
    now = storage.alarm;
    same("a job that failed is run again for its instant", await fired(storage, kept), [["fails", at]]);
  }
  same("the waits of a job that fails", waits, [2_000, 4_000, 8_000, 16_000, 32_000, 64_000]);
  check(`the last failure is said: ${lines.at(-1)}`, lines.at(-1).includes("failed, and is not run again"));
  same("a job given up on is not kept", storage.entries.size, 0);

  // One that succeeds as it is run again is done.
  let tries = 0;
  does.fails = async () => {
    tries += 1;
    if (tries < 2) throw new Error("it failed");
  };
  await kept.wake("fails", now);
  now += 1;
  await fired(storage, kept);
  now = storage.alarm;
  await fired(storage, kept);
  same("a job that was run again is done", [tries, storage.entries.size, storage.alarm], [2, 0, null]);
}

// A job woken while the same one waits to be run again: one run does both.
{
  const storage = new Storage();
  const kept = made(storage);
  const at = now;
  does.fails = async () => {
    throw new Error("it failed");
  };
  await kept.wake("fails", at);
  now += 1;
  await fired(storage, kept);
  delete does.fails;
  await kept.wake("fails", now + 2_000);
  same("a wake beside one to run again is kept beside it", storage.entries.size, 2);
  now += 2_000;
  same("one run does both", await fired(storage, kept), [["fails", now]]);
  same("both are done", storage.entries.size, 0);
}

// An object let go of before its alarm, and one as its job runs, which counts as failed.
{
  const storage = new Storage();
  await made(storage).wake("slow", now + 10);
  now += 10;
  let never = true;
  does.slow = () => (never ? new Promise(() => {}) : undefined);
  const at = now;
  const cut = made(storage);
  storage.alarm = null;
  ran.length = 0;
  void cut.alarm({ retryCount: 0 });
  while (ran.length === 0) await new Promise(setImmediate);
  same("a job is run by an object made again", ran, [["slow", at]]);
  same("a job that runs is kept to run again", [...storage.entries.values()].map(({ failed }) => failed), [1]);
  never = false;
  // The platform fires an alarm that was cut again, here before the wait is over.
  const early = made(storage);
  ran.length = 0;
  same("a job whose run was cut waits as one that failed", await early.alarm({ retryCount: 1 }), { ran: [], next: at + 2_000 });
  same("it is not run sooner", ran, []);
  now = storage.alarm;
  same("a job whose run was cut is run again", await fired(storage, made(storage)), [["slow", at]]);
  same("and then done", [storage.entries.size, storage.alarm], [0, null]);

  // One that takes its object down at its last try is kept no more.
  const last = made(storage);
  await last.wake("slow", now);
  for (const wake of storage.entries.values()) wake.failed = 6;
  never = true;
  now += 1;
  ran.length = 0;
  storage.alarm = null;
  void last.alarm({ retryCount: 0 });
  while (ran.length === 0) await new Promise(setImmediate);
  same("one cut at its last try is given up on", [storage.entries.size, storage.alarm], [0, null]);
}

// A job that wakes another as it runs, kept as it is done; and one woken meanwhile.
{
  const storage = new Storage();
  const kept = made(storage);
  const began = now;
  does.chime = async (given) => {
    given.wake("tick", began + 500);
    await kept.wake("tock", began + 400);
  };
  await kept.wake("chime", began);
  now += 1;
  same("the job that wakes another runs", await fired(storage, kept), [["chime", began]]);
  same("what it woke and what was woken meanwhile are kept", [storage.entries.size, storage.alarm], [2, began + 400]);
  now = began + 500;
  same("and each runs", await fired(storage, kept), [["tock", began + 400], ["tick", began + 500]]);
  // What work that was left wakes is kept too, beside a job that failed and once its
  // job is done.
  does.chime = async (given) => {
    given.wake("tick", now);
    throw new Error("it failed");
  };
  await kept.wake("chime", now);
  now += 1;
  await fired(storage, kept);
  const jobs = () => [...storage.entries.values()].map(({ job }) => job).sort();
  same("what left work wakes beside a job that failed", jobs(), ["chime", "tick"]);
  let late;
  does.chime = async (given) => {
    late = given;
  };
  now += 2_000;
  await fired(storage, kept);
  same("each ran", jobs(), []);
  await late.wake("tock", now + 50);
  await new Promise((done) => setTimeout(done, 20));
  same("what left work wakes once its job is done", [jobs(), storage.alarm], [["tock"], now + 50]);
}

// A job has so many wakes waiting, and another job is none the worse for it.
{
  const storage = new Storage();
  const kept = made(storage);
  for (let at = 1; at <= 1_024; at += 1) await kept.wake("tick", now + at);
  holds("one wake too many", await refusal(kept.wake("tick", now + 2_000)), "the job `tick` has 1024 wakes waiting");
  await kept.wake("tick", now + 1_024);
  await kept.wake("tock", now + 2_000);
  same("how many are kept", storage.entries.size, 1_025);
  // One a run wakes past it is said, and the run done all the same.
  does.chime = async (given) => given.wake("tick", now + 9_000);
  await kept.wake("chime", now);
  now += 1;
  storage.entries = new Map([...storage.entries].filter(([, { job, at }]) => job !== "tick" || at > now));
  await kept.wake("tick", now + 5_000);
  now += 1;
  lines.length = 0;
  await fired(storage, kept);
  holds("one a run wakes too many", lines.join(), "is not kept");
  same("the run is done", [...storage.entries.values()].some(({ job }) => job === "chime"), false);
  delete does.chime;
}

// A job woken as it runs runs again: for a later instant, and for the one it runs for.
{
  const storage = new Storage();
  const kept = made(storage);
  const at = now;
  for (const again of [at, at + 300]) {
    let once = true;
    does.tick = async () => {
      if (once) await kept.wake("tick", again);
      once = false;
    };
    await kept.wake("tick", at);
    now += 1;
    same(`a job woken for ${again - at} as it runs`, await fired(storage, kept), [["tick", at]]);
    same("is kept to run again", storage.entries.size, 1);
    now = Math.max(now + 1, again);
    same("and runs again", await fired(storage, kept), [["tick", again]]);
    same("once", [storage.entries.size, storage.alarm], [0, null]);
  }
  delete does.tick;
}

// A class that extends it has the object's one alarm for a use of its own, every 60
// seconds here, whether it sets its own before the wakes' or after it.
const MINUTE = 60_000;
for (const order of ["after", "before"]) {
  const held = [];
  let during;
  const Held = class extends Woken {
    async hold() {
      let due = (await this.ctx.storage.getHeld()) ?? now;
      if (due <= now) {
        held.push(now);
        await during?.();
        due = now + MINUTE;
        this.ctx.storage.held = due;
      }
      return due;
    }

    async alarm(info) {
      if (order === "before") {
        await this.ctx.storage.setAlarm(await this.hold());
        this.told = await super.alarm(info);
        return;
      }
      this.told = await super.alarm(info);
      const due = await this.hold();
      const set = await this.ctx.storage.getAlarm();
      if (set === null || set > due) await this.ctx.storage.setAlarm(due);
    }
  };
  const storage = new Storage();
  storage.getHeld = async () => storage.held;
  const both = new Held({ storage, waitUntil: () => {} }, { NAME: "notes" });
  const began = now;
  storage.alarm = now;
  same(`${order}: an alarm of the class's own alone`, await fired(storage, both), []);
  same("what it is told of it", both.told, { ran: [], next: undefined });
  same("its own alarm stands", [held, storage.alarm], [[began], began + MINUTE]);

  // A wake sooner than its own, and one later: its own is neither lost nor moved later.
  await both.wake("late", began + MINUTE + 5_000);
  same("a later wake moves its alarm nowhere", storage.alarm, began + MINUTE);
  await both.wake("soon", began + 10_000);
  same("a sooner one has the alarm", storage.alarm, began + 10_000);
  now = began + 10_000;
  same("the sooner runs", await fired(storage, both), [["soon", now]]);
  const ran = [{ job: "soon", at: now, failed: false }];
  same("what it is told of that", both.told, { ran, next: began + MINUTE + 5_000 });
  same("its own is next, and nothing was held meanwhile", [held.length, storage.alarm], [1, began + MINUTE]);
  now = began + MINUTE;
  same("its own fires for itself", await fired(storage, both), []);
  same("the wake left is next", [held.length, storage.alarm], [2, began + MINUTE + 5_000]);
  now = storage.alarm;
  same("and runs", await fired(storage, both), [["late", now]]);
  same("its own goes on with no wake left", [held.length, storage.alarm], [2, began + 2 * MINUTE]);

  // A wake left while the class is at work of its own.
  now = storage.alarm;
  during = () => both.wake("meanwhile", now + 1_000);
  await fired(storage, both);
  same("a wake left as it holds has the alarm", storage.alarm, now + 1_000);
  now = storage.alarm;
  during = undefined;
  same("and runs at its instant", await fired(storage, both), [["meanwhile", now]]);
  same("its own is next again", [held.length, storage.alarm], [3, began + 3 * MINUTE]);
}

// An alarm whose storage is down throws, and its wakes stay; the last time it says so.
{
  const storage = new Storage();
  const kept = made(storage);
  await kept.wake("tick", now);
  storage.broken = true;
  for (const [retryCount, told] of [[5, false], [6, true]]) {
    lines.length = 0;
    const threw = await kept.alarm({ retryCount }).then(
      () => "nothing",
      (error) => error.message,
    );
    same("an alarm whose storage is down", threw, "the storage is down");
    same(`what is said at the retry ${retryCount}`, lines.some((line) => line.includes("at its last retry")), told);
  }
  const bare = await kept.alarm().then(
    () => "nothing",
    (error) => error.message,
  );
  same("an alarm that is told nothing of its retries", bare, "the storage is down");
  storage.broken = false;
  same("its wakes stay", storage.entries.size, 1);
  // An alarm that fires with nothing due is set for what is first.
  const later = new Storage();
  const early = made(later);
  await early.wake("tick", now + 100);
  later.alarm = null;
  await early.alarm();
  same("an alarm that fires early is set again", later.alarm, now + 100);
}

// What is no wake is refused, and one past the last instant is kept at the last.
{
  const storage = new Storage();
  const kept = made(storage);
  for (const [job, at] of [[7, now], ["tick", -1], ["tick", Number.NaN], ["tick", undefined]]) {
    const refused = await kept.wake(job, at).then(
      () => "kept",
      (error) => error.constructor.name,
    );
    same(`a wake of ${job} at ${at}`, refused, "TypeError");
  }
  await kept.wake("tick", 1e300);
  same("a wake past the last instant", storage.alarm, 8_640_000_000_000_000);
}

// The object serves requests with its own ports, and keeps what an answer wakes.
{
  const storage = new Storage();
  const answer = await made(storage).fetch(new Request(`http://localhost/tick?at=${now + 7}`));
  same("the object answers with its own ports", await answer.text(), "notes");
  same("what an answer wakes is kept", storage.alarm, now + 7);
}

// `waker` leaves a job with the one object of its name, kept before the answer is sent.
{
  const asked = [];
  const storage = new Storage();
  const namespace = {
    getByName(name) {
      asked.push(name);
      const kept = made(storage);
      return {
        async wake(job, at) {
          await new Promise(setImmediate);
          return kept.wake(job, at);
        },
      };
    },
  };
  const served = host(app, { name: "worker" });
  const wakes = () => new Request(`http://localhost/tick?at=${now + 7}`);
  const within = [];
  await served.fetch(wakes(), { wake: waker(namespace), waitUntil: (work) => within.push(work) });
  same("a wake is kept within waitUntil as well, as one left work wakes is", within.length, 1);
  same("a wake is kept before the answer is sent", storage.alarm, now + 7);
  await served.fetch(wakes(), { wake: waker(namespace, "reminders") });
  same("the object a wake is left with", asked, ["wakes", "reminders"]);
  // One that cannot be kept is said, and the answer sent.
  storage.broken = true;
  lines.length = 0;
  const answer = await served.fetch(wakes(), { wake: waker(namespace) });
  same("the answer whose wake was not kept", await answer.text(), "worker");
  check(`what is said of it: ${lines}`, lines.some((line) => line.includes("the job `tick` could not be left to run later")));
  // With no `wake`, none is handed on.
  does.unhanded = async (given) => check("no `wake` is handed on where none is", given.wake === undefined);
  await served.run("unhanded", now);
}

console.error = error;
said(failures);
