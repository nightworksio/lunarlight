// Runs a script that `lunarlight_testkit::conforms_in_node!` names, and ends it where it
// says nothing for too long or runs for too long, as one does whose host never answers.
//
// usage: node limited.mjs [--within=<silent>,<whole>] <script> [<argument>...]
//
// `silent` and `whole` are seconds, SILENT and WHOLE where they are not given. What the
// script writes to either output counts as said, and so does what a program it starts
// writes to one it inherits: cargo names each crate it builds. A cargo that waits for the
// lock another holds says so once, and the script is not silent while it waits.
//
// The script leads a process group of its own, which every program it starts is in: a
// host is a child of the script's, and would outlive it. The group is killed whole at a
// limit, and once the script ended, however it did, so a host it left behind holds
// nothing open. It is killed as well where this process is told to end, as nextest does
// with the tests that run when another failed. Windows has no such group. There the
// script and all that descends from it are ended at a limit, and what a script that ended
// by itself left behind stays.
//
// What the script wrote is written once it ended, and its answer is its own. At a limit
// nothing is written to the standard output, whatever the script said there, and the
// error names the script and holds the last lines of both.
import { spawn, spawnSync } from "node:child_process";

// The longest a build goes without naming a crate takes less than this.
const SILENT = 120;
// nextest ends a test after 300 seconds, with no word of why (.config/nextest.toml), so
// the script ends well before. The slowest takes some 150 on a runner of CI's.
const WHOLE = 240;

// What cargo says last where another holds the lock it waits for, whose build may take
// as long as the whole script is let.
const WAITS = /Blocking waiting for file lock on [^\n]*\n$/u;

const LAST_LINES = 40;
// How long what was written may take to arrive once every process that wrote it is dead.
const DRAINED = 5;
const WINDOWS = process.platform === "win32";
// Windows' own, and not the first of that name on the PATH.
const TASKKILL = String.raw`${process.env.SystemRoot}\System32\taskkill.exe`;

const given = process.argv.slice(2);
const within = given[0]?.startsWith("--within=") ? given.shift().slice("--within=".length).split(",") : [SILENT, WHOLE];
const [silent, whole] = within.map(Number);
const [name, ...rest] = given;
// A limit that is no number fails this as well.
const limits = silent > 0 && whole > 0;
if (name === undefined || !limits) {
  console.error("usage: node limited.mjs [--within=<silent>,<whole>] <script> [<argument>...]");
  process.exit(2);
}

const script = spawn(process.execPath, [name, ...rest], { detached: !WINDOWS, stdio: ["ignore", "pipe", "pipe"] });
const said = { stdout: [], stderr: [] };
// Why the script was ended, where it was.
let why;
// Whether what was said last is that a cargo waits for another.
let waits = false;

// Kills the script and all it started.
const kill = () => {
  if (script.pid === undefined) return;
  if (WINDOWS) {
    if (script.exitCode === null) spawnSync(TASKKILL, ["/pid", String(script.pid), "/t", "/f"], { stdio: "ignore" });
    return;
  }
  try {
    process.kill(-script.pid, "SIGKILL");
  } catch (error) {
    // No process of the group is left.
    if (error.code !== "ESRCH") throw error;
  }
};

const end = (reason) => {
  why ??= reason;
  kill();
};

const atWhole = setTimeout(() => end(`it ran past ${whole} s`), whole * 1000);
const atSilence = setTimeout(() => {
  if (waits) atSilence.refresh();
  else end(`it said nothing for ${silent} s`);
}, silent * 1000);
for (const signal of ["SIGHUP", "SIGINT", "SIGTERM"]) process.on(signal, () => end(`it was told to by ${signal}`));

for (const output of ["stdout", "stderr"]) {
  script[output].on("data", (piece) => {
    said[output].push(piece);
    waits = WAITS.test(piece.toString());
    atSilence.refresh();
  });
}

script.on("exit", () => {
  clearTimeout(atWhole);
  clearTimeout(atSilence);
  kill();
  // What left the group may still hold an output open.
  setTimeout(() => {
    script.stdout.destroy();
    script.stderr.destroy();
  }, DRAINED * 1000).unref();
});

const lastLines = (output) => {
  const lines = Buffer.concat(said[output]).toString().trimEnd().split("\n").slice(-LAST_LINES);
  return lines.join("\n") === "" ? `its ${output} is empty` : `the last of its ${output}:\n${lines.join("\n")}`;
};

script.on("error", (error) => {
  why ??= `it could not be started: ${error.message}`;
});
script.on("close", (code) => {
  clearTimeout(atWhole);
  clearTimeout(atSilence);
  if (why === undefined) {
    process.stdout.write(Buffer.concat(said.stdout));
    process.stderr.write(Buffer.concat(said.stderr));
    process.exitCode = code ?? 1;
    return;
  }
  process.stderr.write(`${name} was ended: ${why}\n${lastLines("stdout")}\n${lastLines("stderr")}\n`);
  process.exitCode = 1;
});
