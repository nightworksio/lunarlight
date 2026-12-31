// Builds the example `gateway_probe` into a Worker, with this crate's worker.js
// as its main module, runs it inside workerd, and prints what failed of it, or
// that it conforms: how its gateway shows itself, and its object's alarm, which
// begins a bot's session where none runs and nothing where one does. The gateway
// is aimed at an address on this machine, which the sockets' policy refuses, so
// nothing reaches Discord: each serving begun is one connection that the bot is
// told it lost, and then a wait of an hour.
//
// Miniflare is found in the directory LUNARLIGHT_MINIFLARE names, as the
// crate's other tests inside workerd find it.
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { Lost, onFreePort } from "../../lunarlight-moth/tests/hosts.mjs";

const { Miniflare } = createRequire(join(process.env.LUNARLIGHT_MINIFLARE, "from.js"))("miniflare");

const crate = join(import.meta.dirname, "..");
const built = execFileSync(
  "cargo",
  ["build", "--example", "gateway_probe", "--features", "gateway", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*gateway_probe\.wasm"/)[0]);

// What failed, each in a line of its own.
const failed = [];
const check = (what, held) => {
  if (!held) failed.push(what);
};

// Whether `holds` comes to hold within `ms` milliseconds, asked again every
// fifty.
const eventually = async (holds, ms = 5000) => {
  const deadline = Date.now() + ms;
  while (!(await holds())) {
    if (Date.now() >= deadline) return false;
    await sleep(50);
  }
  return true;
};

// Each line the Worker wrote to its console.
const logged = [];
const LOST = "the bot lost its connection";
const losses = () => logged.filter((message) => message.includes(LOST));

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "app", wasm]);
  // The JavaScript a crate writes inline is a module of its own under snippets/,
  // which app.js imports.
  const snippets = existsSync(join(out, "snippets"))
    ? readdirSync(join(out, "snippets"), { recursive: true })
        .filter((path) => path.endsWith(".js"))
        .map((path) => join("snippets", path))
    : [];
  const { port, worker } = await onFreePort(async (port) => {
    const worker = new Miniflare({
      host: "127.0.0.1",
      port,
      cf: false,
      handleRuntimeStdio(stdout, stderr) {
        stdout.pipe(process.stderr);
        stderr.pipe(process.stderr);
      },
      handleStructuredLogs({ level, message }) {
        logged.push(message);
        process.stderr.write(`${level} ${message}\n`);
      },
      modules: [
        { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
        { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
        { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
        ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
      ],
      durableObjects: { HELD: { className: "Held", useSQLite: true } },
      compatibilityDate: "2026-07-01",
    });
    try {
      await worker.ready;
    } catch (error) {
      await worker.dispose().catch(() => {});
      throw new Lost(String(error));
    }
    return { port, worker };
  });
  const ask = (path, init) => worker.dispatchFetch(`http://127.0.0.1:${port}${path}`, init);
  try {
    // How the gateway shows itself: how often its alarm comes round, and
    // nothing of its token.
    const shown = await (await ask("/gateway")).text();
    check(`the gateway shows itself as ${shown}`, shown === "DiscordGateway { every: 3600s, .. }");

    // The object's alarm, set for a tenth of a second from now, comes round
    // and is set again for the gateway's hour: the hour less a moment.
    const woken = async () => {
      const set = await (await ask("/bots/one/wake", { method: "POST" })).text();
      check(`an alarm is set a moment from now, not ${set}`, set === "0");
      return eventually(async () => Number(await (await ask("/bots/one")).text()) > 3_000);
    };

    // None runs in the object, so the alarm begins a serving: its one
    // connection is refused, and the bot told so.
    check("the first alarm comes round", await woken());
    check(`the first alarm begins a serving, which loses its connection: ${losses()}`, await eventually(() => losses().length === 1));

    // That serving waits an hour to connect again, so the next alarm finds
    // it running and begins nothing.
    check("the second alarm comes round", await woken());
    await sleep(500);
    check(`the second alarm begins no serving beside the one that runs: ${losses()}`, losses().length === 1);
  } finally {
    await worker.dispose();
  }
} finally {
  rmSync(out, { recursive: true });
}

console.log(failed.length === 0 ? "it conforms" : failed.join("\n"));
