// Builds the example `slack_probe` into a Worker, runs it inside workerd as
// probe.mjs says, against a Slack of this script's own, and prints what failed of
// it, or that it conforms: that the one alarm of an object begins an app's session
// and a bot's beside it, and nothing where both run; that each envelope is
// acknowledged once, within the three seconds Slack gives it, and one that cannot
// be read holds up no other; that a connection Slack is about to end serves on
// until the next is greeted; that the app's work is dropped and told where it does
// not end in its time; and that no event is handed over twice, by the object that
// was handed it or by the one that is made in its place.
//
// The Slack is a Worker every request of the app's goes to, whatever its host. It
// answers for a connection, greets each, keeps what it is told over it and sends
// what the script has it send.
import { setTimeout as sleep } from "node:timers/promises";

import { DATE, built, check, concluded, eventually, served, within, woken } from "./probe.mjs";

const HALF = 1_800;

// An object's instance keeps the sockets and what was said for as long as it runs,
// which it does while a socket it accepted is open.
const SLACK = `import { DurableObject } from "cloudflare:workers";

export class Slack extends DurableObject {
  told = [];
  sockets = new Map();

  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/api/apps.connections.open") {
      this.told.push({ asked: request.headers.get("authorization") });
      const ticket = this.told.length;
      return Response.json({ ok: true, url: "wss://wss-primary.slack.com/link/?ticket=" + ticket });
    }
    if (url.pathname === "/link/") {
      const link = this.sockets.size + 1;
      const [client, server] = Object.values(new WebSocketPair());
      server.accept();
      server.addEventListener("message", ({ data }) => this.told.push({ link, said: JSON.parse(data) }));
      server.addEventListener("close", ({ code }) => {
        this.told.push({ link, closed: code });
        server.close(code);
      });
      this.sockets.set(link, server);
      this.told.push({ link, opened: true });
      server.send(JSON.stringify({ type: "hello", num_connections: 1 }));
      return new Response(null, { status: 101, webSocket: client });
    }
    if (url.pathname === "/send") {
      const { link, frame } = await request.json();
      this.sockets.get(link).send(frame);
      return new Response("sent");
    }
    return Response.json(this.told);
  }
}

export default {
  fetch: (request, env) => env.SLACK.get(env.SLACK.idFromName("slack")).fetch(request),
};`;

const slack = {
  name: "slack",
  modules: true,
  script: SLACK,
  durableObjects: { SLACK: "Slack" },
  compatibilityDate: DATE,
};

// Slack as the script asks it: what it was told, the links it greeted, and a
// frame sent over one.
const asking = async (worker) => {
  const fetcher = await worker.getWorker("slack");
  const told = async () => (await fetcher.fetch("http://slack.test/told")).json();
  const send = (link, frame) =>
    fetcher.fetch("http://slack.test/send", {
      method: "POST",
      body: JSON.stringify({ link, frame: typeof frame === "string" ? frame : JSON.stringify(frame) }),
    });
  // Each acknowledgement of the envelope `id`.
  const acknowledged = async (id) => (await told()).filter(({ said }) => said?.envelope_id === id);
  const opened = async (link) => (await told()).some((one) => one.link === link && one.opened);
  return { told, send, acknowledged, opened };
};

const event = (envelope_id, event_id, text = "hi") => ({
  envelope_id,
  type: "events_api",
  accepts_response_payload: false,
  payload: { type: "event_callback", event_id, event: { type: "message", text } },
});

await within((out) =>
  within(async (kept) => {
    const app = { modules: built("slack_probe", out), outboundService: "slack" };
    const shared = { durableObjectsPersist: kept };

    await served(app, [slack], shared, async (ask, logged, worker) => {
      const { told, send, acknowledged, opened } = await asking(worker);
      const lines = (line) => logged.filter((message) => message.includes(line));
      const handed = (id) => lines(`the app was handed ${id}`).length;

      const shown = await (await ask("/gateway")).text();
      check(`the gateway shows itself as ${shown}`, shown === "SlackGateway { every: 1800s, .. }");

      // The one alarm begins both sessions, and is set for the sooner of their
      // two periods.
      check("the first alarm comes round for the sooner of the two", await woken(ask, "one", HALF));
      check("the alarm begins the app's session", await eventually(() => opened(1)));
      check("the alarm begins the bot's session too", await eventually(() => lines("the bot lost its connection").length === 1));
      const [{ asked }] = await told();
      check("the connection is asked for with the app's token", asked === "Bearer a token of no app");

      // Both run, so the next alarm begins neither again.
      check("the second alarm comes round", await woken(ask, "one", HALF));
      await sleep(500);
      const asks = (await told()).filter((one) => one.asked !== undefined).length;
      check(`the second alarm begins no session beside those that run: ${asks}`, asks === 1);
      check("nor the bot's", lines("the bot lost its connection").length === 1);

      // One that cannot be read, and then one that can.
      await send(1, '{"envelope_id":1,"type":"events_api"}');
      await send(1, event("e-1", "Ev1"));
      check("an envelope after one not read is acknowledged", await eventually(async () => (await acknowledged("e-1")).length === 1));
      check("the app is told of the one not read", await eventually(() => lines("the app is told of a frame: malformed").length === 1));
      check("the app is handed the other", await eventually(() => handed("e-1") === 1));

      // The app takes longer than Slack waits, and is waited for no longer.
      const sent = Date.now();
      await send(1, event("e-2", "Ev2", "slow"));
      check("an event is acknowledged in time", await eventually(async () => (await acknowledged("e-2")).length === 1, 2_500));
      check("before the app is done with it", lines("the app is done with e-2").length === 0 && Date.now() - sent < 3_000);
      check("and the app is done with it after", await eventually(() => lines("the app is done with e-2").length === 1, 10_000));

      // A slash command's acknowledgement carries the app's answer.
      await send(1, { envelope_id: "c-1", type: "slash_commands", accepts_response_payload: true, payload: { command: "/go" } });
      check("a command is acknowledged", await eventually(async () => (await acknowledged("c-1")).length === 1));
      const [answer] = await acknowledged("c-1");
      check("with the app's answer", answer?.said.payload?.text === "done");

      // The event Slack heard nothing of is delivered again, in another envelope.
      await send(1, { ...event("e-3", "Ev1"), retry_attempt: 1, retry_reason: "timeout" });
      check("an event delivered again is acknowledged", await eventually(async () => (await acknowledged("e-3")).length === 1));
      await sleep(200);
      check("and handed over no more", handed("e-3") === 0);

      // Slack is about to end the connection: it serves on until the next is greeted.
      await send(1, { type: "disconnect", reason: "warning" });
      await send(1, event("e-4", "Ev4"));
      check("the connection about to end serves on", await eventually(async () => (await acknowledged("e-4"))[0]?.link === 1));
      check("the next is opened", await eventually(() => opened(2)));
      check("the one before it is closed", await eventually(async () => (await told()).some((one) => one.link === 1 && one.closed !== undefined)));
      const order = await told();
      const at = (holds) => order.findIndex(holds);
      check(
        "the next is opened before the one it takes over from ends",
        at((one) => one.link === 2 && one.opened) < at((one) => one.link === 1 && one.closed !== undefined),
      );
      await send(2, event("e-5", "Ev5"));
      check("the next serves", await eventually(async () => (await acknowledged("e-5"))[0]?.link === 2));

      // Work that does not end is dropped, and the session goes on beside it.
      await send(2, event("e-10", "Ev10", "cut"));
      check("the app has an event it is never done with", await eventually(() => handed("e-10") === 1));
      const dropped = () => lines("of Slack's was dropped, as it was not done within 8s").length;
      check("which is dropped in time, and said", await eventually(() => dropped() === 1, 15_000));
      await send(2, event("e-11", "Ev11"));
      check("and the session goes on", await eventually(async () => (await acknowledged("e-11")).length === 1));

      // Work under way as the object is let go of.
      await send(2, event("e-6", "Ev6", "cut"));
      check("an event the app is not done with is acknowledged", await eventually(async () => (await acknowledged("e-6")).length === 1));
      check("and the app has it", await eventually(() => handed("e-6") === 1));
      const said = (await told()).filter((one) => one.said !== undefined).map((one) => one.said.envelope_id);
      check(`each envelope is acknowledged once: ${said}`, new Set(said).size === said.length);
    });

    // The object made again, with the storage of the one before it.
    await served(app, [slack], shared, async (ask, logged, worker) => {
      const { send, acknowledged, opened } = await asking(worker);
      const handed = (id) => logged.filter((message) => message.includes(`the app was handed ${id}`)).length;
      check("the alarm of the object made again comes round", await woken(ask, "one", HALF));
      check("and begins the app's session again", await eventually(() => opened(1)));
      for (const [envelope, id] of [["e-7", "Ev6"], ["e-8", "Ev1"], ["e-9", "Ev9"]]) await send(1, event(envelope, id));
      check("what is delivered after is acknowledged", await eventually(async () => (await acknowledged("e-9")).length === 1));
      check("a new event is handed over", await eventually(() => handed("e-9") === 1));
      check("those of before are acknowledged", (await acknowledged("e-7")).length === 1 && (await acknowledged("e-8")).length === 1);
      check("and none is handed over twice", handed("e-7") === 0 && handed("e-8") === 0);
    });
  }),
);
concluded();
