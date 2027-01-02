// Builds the example `gateway_probe` into a Worker, runs it inside workerd as
// probe.mjs says, and prints what failed of it, or that it conforms: how its
// gateway shows itself, and its object's alarm, which begins a bot's session
// where none runs and nothing where one does. The gateway is aimed at an address
// on this machine, which the sockets' policy refuses, so nothing reaches
// Discord: each serving begun is one connection that the bot is told it lost,
// and then a wait of an hour.
//
// Then it runs the same Worker against a Discord of this script's own, a Worker
// every connection of the bot's goes to: a dispatch the bot hangs on is dropped
// in time and said, the session goes on, and the object made again takes the
// session up from the place after it.
import { setTimeout as sleep } from "node:timers/promises";

import { DATE, built, check, concluded, eventually, served, within, woken } from "./probe.mjs";

const HOUR = 3_600;
const LOST = "the bot lost its connection";

// An object's instance keeps the last socket and what was said for as long as it
// runs, which it does while a socket it accepted is open.
const DISCORD = `import { DurableObject } from "cloudflare:workers";

export class Discord extends DurableObject {
  told = [];

  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/send") {
      this.socket.send(await request.text());
      return new Response("sent");
    }
    if (url.pathname === "/told") return Response.json(this.told);
    const [client, server] = Object.values(new WebSocketPair());
    server.accept();
    server.addEventListener("message", ({ data }) => {
      const said = JSON.parse(data);
      this.told.push(said);
      if (said.op === 2) server.send(JSON.stringify({ op: 0, s: 1, t: "READY", d: { session_id: "abc" } }));
    });
    this.socket = server;
    server.send(JSON.stringify({ op: 10, d: { heartbeat_interval: 41250 } }));
    return new Response(null, { status: 101, webSocket: client });
  }
}

export default {
  fetch: (request, env) => env.DISCORD.get(env.DISCORD.idFromName("discord")).fetch(request),
};`;

const discord = {
  name: "discord",
  modules: true,
  script: DISCORD,
  durableObjects: { DISCORD: "Discord" },
  compatibilityDate: DATE,
};

// Discord as the script asks it: what it was told of an opcode, and a message it
// dispatches.
const asking = async (worker) => {
  const fetcher = await worker.getWorker("discord");
  const told = async (op) => (await (await fetcher.fetch("http://discord.test/told")).json()).filter((said) => said.op === op);
  const message = (s, content) =>
    fetcher.fetch("http://discord.test/send", {
      method: "POST",
      body: JSON.stringify({ op: 0, s, t: "MESSAGE_CREATE", d: { content } }),
    });
  return { told, message };
};

await within(async (out) => {
  const modules = built("gateway_probe", out);
  await served({ modules }, [], {}, async (ask, logged) => {
    const losses = () => logged.filter((message) => message.includes(LOST));

    // How the gateway shows itself: how often its alarm comes round, and
    // nothing of its token.
    const shown = await (await ask("/gateway")).text();
    check(`the gateway shows itself as ${shown}`, shown === "DiscordGateway { every: 3600s, .. }");

    // The object's alarm comes round and is set again for the gateway's hour.
    // None runs in the object, so the alarm begins a serving: its one
    // connection is refused, and the bot told so.
    check("the first alarm comes round", await woken(ask, "one", HOUR));
    check(`the first alarm begins a serving, which loses its connection: ${losses()}`, await eventually(() => losses().length === 1));

    // That serving waits an hour to connect again, so the next alarm finds
    // it running and begins nothing.
    check("the second alarm comes round", await woken(ask, "one", HOUR));
    await sleep(500);
    check(`the second alarm begins no serving beside the one that runs: ${losses()}`, losses().length === 1);
  });

  await within(async (kept) => {
    const bot = { modules, bindings: { DISCORD: "yes" }, outboundService: "discord" };
    const shared = { durableObjectsPersist: kept };
    await served(bot, [discord], shared, async (ask, logged, worker) => {
      const { told, message } = await asking(worker);
      const lines = (line) => logged.filter((message) => message.includes(line)).length;
      const dropped = () => lines("was dropped, as it was not done within 2s");
      check("the alarm comes round", await woken(ask, "two", HOUR));
      check("the bot identifies", await eventually(async () => (await told(2)).length === 1));
      check("and is ready", await eventually(() => lines("the bot was handed READY 1") === 1));

      // It hangs on one, and is handed the next once its time is over.
      await message(2, "hung");
      await message(3, "hi");
      check("the bot is handed the one it hangs on", await eventually(() => lines("the bot was handed MESSAGE_CREATE 2") === 1));
      check("which holds the next up", lines("the bot was handed MESSAGE_CREATE 3") === 0);
      check("it is dropped in time, and said", await eventually(() => dropped() === 1, 10_000));
      check("with its number", lines("of the sequence number 2") === 1);
      check("and the session goes on", await eventually(() => lines("the bot was handed MESSAGE_CREATE 3") === 1));

      await message(4, "hung");
      check("another is dropped too", await eventually(() => dropped() === 2, 10_000));
      // Its place is kept right after it was said.
      await sleep(500);
    });

    // The object made again, with the storage of the one before it.
    await served(bot, [discord], shared, async (ask, _logged, worker) => {
      const { told } = await asking(worker);
      check("the alarm of the object made again comes round", await woken(ask, "two", HOUR));
      check("and the session is taken up again", await eventually(async () => (await told(6)).length === 1));
      const [resumed] = await told(6);
      check(`from the place after the one dropped: ${resumed?.d.seq}`, resumed?.d.seq === 4);
    });
  });
});
concluded();
