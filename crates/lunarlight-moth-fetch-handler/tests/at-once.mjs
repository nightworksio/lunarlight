// What the scripts that run a host inside workerd ask of several requests at once, which
// wait for one another in one isolate: for the start of the application, and for the one
// turn `POST /turned` of the hosts' examples lets through. Each answers every way a request
// was not answered as though it had come alone.
import { request } from "node:http";

const pause = (time) => new Promise((done) => setTimeout(done, time));

const MANY = 12;
const host = ["host", "localhost"];

// Sends a request to `port` of this machine and, `after` milliseconds later, resets its
// connection, unanswered. A connection that is only ended is one workerd still answers.
export const hungUp = async (port, { method, path, headers }, after = 200) => {
  const outgoing = request({ host: "127.0.0.1", port, method, path, headers: headers.flat(), setHost: false, agent: false });
  outgoing.on("error", () => {});
  outgoing.end();
  await pause(after);
  outgoing.socket?.resetAndDestroy();
};

// What each of `count` requests is answered through `send`, a few milliseconds apart, and
// `cut`, where there is one, sent in the place `at` and hung up on.
const together = (count, asked, send, at, cut) =>
  Promise.all(
    Array.from({ length: count }, async (_, place) => {
      await pause(place * 5);
      if (place === at) return cut(asked);
      const { status, body } = await send(asked);
      return `${status} ${body}`;
    }),
  );

// Requests that reach an application nothing started yet, with `headers`: each is
// answered. `port` hangs up on the first of them, which makes the start, where it is given.
export const coldStart = async (send, headers = [], port) => {
  const asked = { method: "GET", path: "/hello", headers: [host, ...headers], body: "" };
  const cut = port === undefined ? undefined : (asked) => hungUp(port, asked, 150);
  const answers = await together(MANY, asked, send, cut ? 0 : undefined, cut);
  const wrong = answers.filter((answer) => answer !== undefined && answer !== "200 hello");
  return wrong.length === 0 ? [] : [`${wrong.length} of ${MANY} at once at a cold start${cut ? ", the first hung up on" : ""}: ${wrong[0].slice(0, 200)}`];
};

// Requests for the one turn, with `headers`: each is answered, and let through in the
// order they came. `port` hangs up on the one in the place `at`, 250 ms after it was sent,
// where it is given: a turn takes 100 ms, so an early one holds it then and a late one
// waits.
export const inTurn = async (send, headers = [], port, at) => {
  const asked = { method: "POST", path: "/turned", headers: [host, ...headers], body: "" };
  const cut = (asked) => hungUp(port, asked, 250);
  const answers = (await together(MANY, asked, send, at, cut)).filter((answer) => answer !== undefined);
  const what = `${MANY} at once for one turn${at === undefined ? "" : `, number ${at} hung up on`}`;
  const wrong = answers.filter((answer) => !/^200 \d+ \d+$/.test(answer));
  if (wrong.length > 0) return [`${wrong.length} of ${what}: ${wrong[0].slice(0, 200)}`];
  const places = answers.map((answer) => answer.split(" ").slice(1).map(Number)).sort(([one], [other]) => one - other);
  const ordered = places.every(([, turn], place) => place === 0 || turn > places[place - 1][1]);
  return ordered ? [] : [`${what} are let through in another order than they came: ${JSON.stringify(places)}`];
};
