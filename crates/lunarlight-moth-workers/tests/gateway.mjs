// Builds the example `gateway_probe` into a Worker, runs it inside workerd as
// probe.mjs says, and prints what failed of it, or that it conforms: how its
// gateway shows itself, and its object's alarm, which begins a bot's session
// where none runs and nothing where one does. The gateway is aimed at an address
// on this machine, which the sockets' policy refuses, so nothing reaches
// Discord: each serving begun is one connection that the bot is told it lost,
// and then a wait of an hour.
import { setTimeout as sleep } from "node:timers/promises";

import { built, check, concluded, eventually, served, within, woken } from "./probe.mjs";

const HOUR = 3_600;
const LOST = "the bot lost its connection";

await within((out) =>
  served({ modules: built("gateway_probe", out) }, [], {}, async (ask, logged) => {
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
  }),
);
concluded();
