// What the scripts that probe a Worker's Durable Object inside workerd share:
// the example built into a Worker, with this crate's worker.js as its main
// module, the Worker run by Miniflare, and the checks they print.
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

// Every Worker here is held to the one date.
export const DATE = "2026-07-01";

// Runs `work` with a directory of its own, which is removed after it.
export const within = async (work) => {
  const directory = mkdtempSync(join(tmpdir(), "lunarlight-"));
  try {
    return await work(directory);
  } finally {
    rmSync(directory, { recursive: true });
  }
};

// The modules of the Worker the example `name` is built into, written to `out`.
export const built = (name, out) => {
  const told = execFileSync(
    "cargo",
    ["build", "--example", name, "--features", "gateway", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
    { cwd: crate, encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
  );
  const wasm = JSON.parse(told.match(new RegExp(`"[^"]*${name}\\.wasm"`))[0]);
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "app", wasm]);
  // The JavaScript a crate writes inline is a module of its own under snippets/,
  // which app.js imports.
  const snippets = existsSync(join(out, "snippets"))
    ? readdirSync(join(out, "snippets"), { recursive: true })
        .filter((path) => path.endsWith(".js"))
        .map((path) => join("snippets", path))
    : [];
  return [
    { type: "ESModule", path: "worker.js", contents: readFileSync(join(crate, "worker.js"), "utf8") },
    { type: "ESModule", path: "app.js", contents: readFileSync(join(out, "app.js"), "utf8") },
    { type: "CompiledWasm", path: "app_bg.wasm", contents: readFileSync(join(out, "app_bg.wasm")) },
    ...snippets.map((path) => ({ type: "ESModule", path, contents: readFileSync(join(out, path), "utf8") })),
  ];
};

// Runs the Worker `app` in workerd, whose objects of the class Held are
// `env.HELD`, with `beside` the Workers beside it and `shared` what all of them
// are run with. Hands `work` a way to ask it, the lines it writes to its console
// from then on, and Miniflare itself.
export const served = async (app, beside, shared, work) => {
  const logged = [];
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
      ...shared,
      workers: [
        {
          name: "app",
          durableObjects: { HELD: { className: "Held", useSQLite: true } },
          compatibilityDate: DATE,
          ...app,
        },
        ...beside,
      ],
    });
    try {
      await worker.ready;
    } catch (error) {
      await worker.dispose().catch(() => {});
      throw new Lost(String(error));
    }
    return { port, worker };
  });
  try {
    await work((path, init) => worker.dispatchFetch(`http://127.0.0.1:${port}${path}`, init), logged, worker);
  } finally {
    await worker.dispose();
  }
};

// What failed, each in a line of its own.
const failed = [];

export const check = (what, held) => {
  if (!held) failed.push(what);
};

// Whether `holds` comes to hold within `ms` milliseconds, asked again every
// fifty.
export const eventually = async (holds, ms = 5000) => {
  const deadline = Date.now() + ms;
  while (!(await holds())) {
    if (Date.now() >= deadline) return false;
    await sleep(50);
  }
  return true;
};

// Sets the alarm of the object `name` a tenth of a second from now, and answers
// whether it came round and was set again for about `seconds` from then.
export const woken = async (ask, name, seconds) => {
  const set = await (await ask(`/bots/${name}/wake`, { method: "POST" })).text();
  check(`an alarm is set a moment from now, not ${set}`, set === "0");
  return eventually(async () => {
    const left = Number(await (await ask(`/bots/${name}`)).text());
    return left > seconds - 600 && left <= seconds;
  });
};

// Prints that it conforms, or each check that failed.
export const concluded = () => console.log(failed.length === 0 ? "it conforms" : failed.join("\n"));
