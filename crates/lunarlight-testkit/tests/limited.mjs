// The scripts that tests/limited.rs has `conforms_in_node!` run: what the first argument
// names, with the second a file that names the child it leaves.
import { spawn } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as waited } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const [, , what, file] = process.argv;

// A program that never ends and holds the script's standard error, as a host does.
const left = () => {
  const child = spawn(process.execPath, ["--eval", "setInterval(() => {}, 1000)"], { stdio: ["ignore", "ignore", "inherit"] });
  child.unref();
  writeFileSync(file, String(child.pid));
};

// Whether the child that `file` names ended, within ten seconds: a dead one is there
// until the system has seen to it.
const gone = async () => {
  const child = Number(readFileSync(file, "utf8"));
  for (let tried = 0; tried < 100; tried++) {
    try {
      process.kill(child, 0);
    } catch {
      return true;
    }
    await waited(100);
  }
  return false;
};

const scripts = {
  // It conforms, and its host never lets it end.
  async silent() {
    left();
    console.log("it conforms");
    console.error("the host is asked");
    setInterval(() => {}, 1000);
  },
  async leaves() {
    left();
    console.log("it conforms");
  },
  // Longer than the silence it is let, and never as long without a word.
  async slow() {
    for (let turn = 0; turn < 14; turn++) {
      console.error(`turn ${turn}`);
      await waited(500);
    }
    console.log("it conforms");
  },
  // A cargo of its waits for another's lock, longer than the silence it is let.
  async locked() {
    console.error("    Blocking waiting for file lock on build directory");
    await waited(7000);
    console.log("it conforms");
  },
  async endless() {
    setInterval(() => console.error("again"), 200);
  },
  async gone() {
    console.log((await gone()) ? "it conforms" : "the child is still there");
  },
  // What runs a script is told to end, as nextest tells it when another test failed.
  async told() {
    const limited = fileURLToPath(new URL("../node/limited.mjs", import.meta.url));
    const runs = spawn(process.execPath, [limited, process.argv[1], "silent", file], { stdio: "ignore" });
    const ended = new Promise((settled) => runs.on("exit", settled));
    while (!existsSync(file) || readFileSync(file, "utf8") === "") await waited(50);
    runs.kill("SIGTERM");
    const code = await ended;
    console.log(code === 1 && (await gone()) ? "it conforms" : `it ended with ${code}`);
  },
};
await scripts[what]();
