// The class of a Durable Object that serves an application of
// lunarlight-moth-fetch and keeps the jobs an answer or a job woke, each run at its
// instant by the object's alarm. It imports `fetch.js` alone: the runtime's own class
// is handed in, so that the module loads on any runtime, and in a test.
//
//     import { DurableObject } from "cloudflare:workers";
//     export class Woken extends object(DurableObject, app, portsOf) {}
//
// A wake is kept in the object's storage until a run took it, and the alarm is set for
// the earliest there is, so an object that is let go of in between is made again by its
// alarm and runs what it kept:
//
// - Two wakes are each run at their own instant, whichever was left first. Two of one
//   job for one instant are one, and those of a job that came meanwhile are one run, for
//   the last of them.
// - One whose instant has passed is run at once, for the instant it was left at.
// - A job that fails is run again two seconds later, and then after waits that double,
//   six times at most, and holds no other job back. So is one whose run was cut, as an
//   object that is let go of cuts one. So a job runs at least once, and is one that may
//   run twice.
// - A job has 1,024 wakes waiting at most, and one more is not kept, which is said.
// - An alarm that could not read or write the storage throws, and the platform fires it
//   again the same way. The wakes stay where they are.
import { host } from "./fetch.js";

// How many times a job whose run failed is run again, and how long it waits first, in
// milliseconds, twice as long each time: what the platform does with an alarm.
const RETRIES = 6;
const WAIT = 2_000;

// The last millisecond after the epoch a `Date` holds, and so an alarm.
const LAST = 8_640_000_000_000_000;

// How many wakes of one job wait at most, as in the ledger of a native process.
const MOST_WAKES = 1_024;

// Where the wakes are in the object's storage, before the instant each is due at.
const WAKES = "lunarlight_wakes:";

// The start of the keys of what is due at `due`: the instant in as many digits as the
// last has, so that the keys are in the order of their instants.
const from = (due) => WAKES + String(due).padStart(16, "0");

// The key of `wake`, due at `due`: its own instant, or later for one that is run again.
const keyOf = (due, { job, at }) => `${from(due)}:${at}:${job}`;

// The wake of `job` at `at`, which no run is before, and its key.
const wakeOf = (job, at) => {
  const wake = { job, at: Math.min(Math.ceil(at), LAST), failed: 0 };
  return [keyOf(wake.at, wake), wake];
};

// What leaves a job with the object `name` of `namespace`, a class `object` made, as the
// `wake` of `given`. One object keeps them all, unless each is named by what it is for.
export const waker =
  (namespace, name = "wakes") =>
  (job, at) =>
    namespace.getByName(name).wake(job, at);

// The class of an object that serves an application of the glue `app`, built with the
// ports `portsOf(env, ctx)` answers, `ctx.storage` among what they may be made of, for
// each object its own. `DurableObject` is the class of `cloudflare:workers`.
export const object = (DurableObject, app, portsOf) =>
  class extends DurableObject {
    #served;

    constructor(ctx, env) {
      super(ctx, env);
      this.#served = host(app, portsOf(env, ctx));
    }

    // The answer to `request`, sent on to the object. A job it wakes is kept here.
    fetch(request) {
      return this.#served.fetch(request, this.#given((job, at) => this.wake(job, at)));
    }

    // Keeps the job `job` until `at`, in milliseconds since the epoch, before it
    // answers: what `waker` asks of the object.
    async wake(job, at) {
      if (typeof job !== "string" || !(at >= 0)) {
        throw new TypeError("a wake is the name of a job and milliseconds since the epoch");
      }
      await this.#write((storage) => this.#keep(storage, job, at));
    }

    // The object's alarm: each job that is due, run.
    async alarm(info) {
      try {
        for (const { keys, wake } of await this.#due()) await this.#run(keys, wake);
        // Where nothing was due, the alarm is set for what is first all the same.
        await this.#write(() => {});
      } catch (error) {
        if (info?.retryCount >= RETRIES) {
          console.error("lunarlight-moth-fetch: an object's alarm failed at its last retry, and the jobs it keeps wait until another is woken");
        }
        throw error;
      }
    }

    // What an event is handed with beside it: `wake`, where a job it woke is left.
    #given(wake) {
      return { waitUntil: (work) => this.ctx.waitUntil(work), wake };
    }

    // What `write` does to the storage and the alarm set for the wake that is first
    // after it, or cleared where there is none, both or neither.
    //
    // An alarm set for now or earlier from within an alarm may be cleared as that one
    // ends, and never fire, so none is set for sooner than a millisecond from now.
    #write(write) {
      return this.ctx.storage.transaction(async (storage) => {
        await write(storage);
        const [first] = (await storage.list({ prefix: WAKES, limit: 1 })).keys();
        if (first === undefined) {
          await storage.deleteAlarm();
          return;
        }
        const due = Number(first.slice(WAKES.length, WAKES.length + 16));
        await storage.setAlarm(Math.max(due, Date.now() + 1));
      });
    }

    // Each job that is due, in the order of their instants: the last of its wakes that
    // have come, which a run does what every one of them asked for by, and their keys.
    async #due() {
      const found = await this.ctx.storage.list({ start: WAKES, end: from(Date.now() + 1) });
      const due = new Map();
      for (const [key, wake] of found) {
        const one = due.get(wake.job) ?? { keys: [], wake };
        one.keys.push(key);
        if (wake.at > one.wake.at) one.wake = wake;
        due.set(wake.job, one);
      }
      return due.values();
    }

    // Keeps a wake of `job` at `at` in `storage`, which holds `MOST_WAKES` of one job at
    // most: one run does what every wake that has come asks for, so the soonest are
    // enough.
    async #keep(storage, job, at) {
      const [key, wake] = wakeOf(job, at);
      const waiting = await storage.list({ prefix: WAKES });
      const others = [...waiting].filter(([other, { job }]) => other !== key && job === wake.job);
      if (others.length >= MOST_WAKES) throw new Error(`the job \`${job}\` has ${MOST_WAKES} wakes waiting, and is not woken once more`);
      await storage.put(key, wake);
    }

    // Runs the job of `wake`, kept under `keys`.
    //
    // It is kept as one to run again before it runs, so that one whose run is cut is
    // not lost, and counts as failed: a job that takes its object down each time is
    // given up on as well. Once it ran it is let go of, and what it woke kept in the
    // same write.
    async #run(keys, wake) {
      const wait = WAIT * 2 ** wake.failed;
      const again = { ...wake, failed: wake.failed + 1 };
      const last = wake.failed >= RETRIES;
      const kept = keyOf(Date.now() + wait, wake);
      await this.#write(async (storage) => {
        for (const key of keys) await storage.delete(key);
        if (!last) await storage.put(kept, again);
      });
      // What the run wakes, and, once that is kept, what work it left wakes after it.
      let woken = [];
      const given = this.#given((job, at) => (woken ? void woken.push([job, at]) : this.wake(job, at)));
      const failure = await this.#served.run(wake.job, wake.at, given).then(
        () => undefined,
        (error) => ({ error }),
      );
      if (failure) {
        const then = last ? "and is not run again" : `and is run again in ${wait / 1_000} s`;
        console.error(`lunarlight-moth-fetch: the job \`${wake.job}\`, which was woken, failed, ${then}`, failure.error);
      }
      const left = woken;
      woken = undefined;
      await this.#write(async (storage) => {
        await storage.delete(kept);
        // The wait is counted from the failure.
        if (failure && !last) await storage.put(keyOf(Date.now() + wait, wake), again);
        for (const [job, at] of left) {
          await this.#keep(storage, job, at).catch((error) => console.error("lunarlight-moth-fetch: a job that was woken is not kept:", error));
        }
      });
    }
  };
