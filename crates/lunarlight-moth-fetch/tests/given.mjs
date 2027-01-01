// What fetch.js hands the module with each request, over glue that stands in for it: the
// `waitUntil` and the `wake` handed in, and what is said of work that is to go on where
// its client hangs up and that nothing waits for. It needs Node alone. Prints that it
// conforms, or each thing that was not as it is to be.
import { said } from "../../lunarlight-moth/tests/hosts.mjs";
import { host } from "../fetch.js";

const failures = [];
const same = (what, found, expected) => {
  const [left, right] = [JSON.stringify(found), JSON.stringify(expected)];
  if (left !== right) failures.push(`${what}: ${left}, not ${right}`);
};

const lines = [];
const { error } = console;
console.error = (line) => lines.push(line);

// The glue: a request is the name of what it does with what it was handed.
const app = {
  Moth: class {
    async fetch(request, given) {
      if (request === "lasts") given.unwaited?.();
      if (request === "wakes") given.wake("tick", 1);
      given.waitUntil(Promise.resolve(request));
      return Object.keys(given).filter((name) => given[name] !== undefined).sort();
    }
  },
};

// A `waitUntil` handed in is the one that is given, and nothing is said of its work.
globalThis.WebSocketPair = class {};
const held = [];
const waitUntil = (work) => held.push(work);
same("what is handed on", await host(app, {}).fetch("lasts", { waitUntil, client: "::1" }), ["client", "waitUntil"]);
same("its work is handed over", [held.length, lines], [1, []]);

// Without one, a Worker's application is told once, at the first work that is to last.
for (const given of [undefined, {}, { waitUntil: undefined }]) {
  lines.length = 0;
  const served = host(app, {});
  same("what stands in for it", await served.fetch("other", given), ["unwaited", "waitUntil"]);
  same("other work is none to speak of", lines, []);
  await served.fetch("lasts", given);
  await served.fetch("lasts", given);
  same("it is said once", lines.length, 1);
  if (!lines[0]?.includes("waitUntil: (work) => ctx.waitUntil(work)")) failures.push(`what to hand in is not said: ${lines}`);
  await host(app, {}).fetch("lasts", given);
  same("and of each application", lines.length, 2);
}

// One with no `waitUntil` and a `wake` has its job kept, and answered for once.
lines.length = 0;
const woken = [];
await host(app, {}).fetch("wakes", { waitUntil: undefined, wake: (job, at) => void woken.push([job, at]) });
same("a job woken where nothing waits", [woken, lines], [[["tick", 1]], []]);

// A process goes on by itself, so nothing is said there.
delete globalThis.WebSocketPair;
await host(app, {}).fetch("lasts");
same("nothing is said in a process", lines, []);

console.error = error;
said(failures);
