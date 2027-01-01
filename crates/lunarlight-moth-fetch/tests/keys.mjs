// What the scripts that serve the example `conformance_fetch` ask of its two groups with
// an `Idempotency-Key`, `/waited` and `/finished`, whose work takes half a second and
// answers how many times it began, and of `/slow`, which takes as long and has no key.
import { request } from "node:http";

const pause = (time) => new Promise((done) => setTimeout(done, time));

const paying = (path, key) => ({ method: "POST", path, headers: [["host", "localhost"], ["idempotency-key", `"${key}"`]], body: "" });

// Each way a request that is sent again, while the first of its key is under way, is not
// given the first's answer once that is done; asked through `send`.
export const waitedFor = async (send) => {
  const first = send(paying("/waited", "first"));
  await pause(100);
  const began = Date.now();
  const again = await send(paying("/waited", "first"));
  const after = Date.now() - began;
  const answers = [await first, again].map(({ status, body }) => `${status} ${body}`);
  const failures = [];
  if (`${answers}` !== "200 1,200 1") failures.push(`one sent again while the first is under way: ${answers}, not 200 1 twice`);
  if (after < 200) failures.push(`one sent again waited ${after} ms, and the first takes 500`);
  const other = await send(paying("/waited", "other"));
  if (other.body !== "2") failures.push(`a key of its own is work of its own: ${other.status} ${other.body}`);
  return failures;
};

// Sends a request to `port` of this machine and hangs up 200 ms later, unanswered.
const hungUp = async (port, { method, path, headers }) => {
  const outgoing = request({ host: "127.0.0.1", port, method, path, headers: headers.flat(), setHost: false, agent: false });
  outgoing.on("error", () => {});
  outgoing.end();
  await pause(200);
  outgoing.destroy();
};

// Each way the work of a request whose client hung up before it was answered is not gone
// on with, and its answer not there when it is sent again. The client hangs up on `port`
// of this machine, and asks again through `send`.
//
// The only place for work left is held until the work is done, so one sent again sooner
// is told `503`, or `409` where it finds the key under way.
export const finished = async (send, port) => {
  await hungUp(port, paying("/finished", "left"));
  let again;
  for (let tried = 0; tried < 50; tried += 1) {
    await pause(100);
    again = await send(paying("/finished", "left"));
    if (again.status !== 503 && again.status !== 409) break;
  }
  const answer = `${again.status} ${again.body}`;
  return answer === "200 1" ? [] : [`one sent again once its client hung up: ${answer}, not 200 1`];
};

// Each way the work of a request with no key is kept going where its client hung up, in
// a runtime that cuts it: one that is answered comes to its end, and one that is hung up
// on never does.
export const cut = async (send, port) => {
  const asked = (path) => ({ method: "GET", path, headers: [["host", "localhost"]], body: "" });
  const done = async () => (await send(asked("/slow/done"))).body;
  await send(asked("/slow"));
  const answered = await done();
  await hungUp(port, asked("/slow"));
  await pause(1_500);
  const left = await done();
  return answered === "1" && left === "1" ? [] : [`ordinary work came to its end ${answered} times, and ${left} once a client hung up, not 1 and 1`];
};
