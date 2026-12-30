// Builds the component and the vectors' own, composes the two, runs what they are under wasmtime, and says
// whether every vector was answered.
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";

const directory = join(import.meta.dirname, "..");
const root = join(directory, "../..");
const TARGET = ["--locked", "--target", "wasm32-wasip2"];
// What cargo made is told as JSON, and what the compiler says of the code to whoever reads.
const TOLD = ["--message-format", "json-render-diagnostics"];
// Optimised a little: unoptimised, the vectors of redact alone take some two minutes, as each text is streamed
// cut at every byte, and a host that says nothing for that long is ended.
const PROFILE = { CARGO_PROFILE_DEV_OPT_LEVEL: "1" };
// The test reads what this script writes for its answer alone, so what a tool says goes to standard error.
const OUT = ["ignore", process.stderr, "inherit"];

// What cargo built as `kind`, a library or a test, named `name`: the one file of it that is a component.
function built(command, kind, name) {
  const said = execFileSync("cargo", [...command, ...TARGET, ...TOLD], {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, ...PROFILE },
    maxBuffer: 2 ** 30,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const made = said
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line))
    .find((said) => said.reason === "compiler-artifact" && said.target.name === name && said.target.kind.includes(kind));
  return made.filenames.find((file) => file.endsWith(".wasm"));
}

const component = built(["build", "--package", "lunarlight-wit-component"], "cdylib", "lunarlight_wit_component");
const vectors = built(["test", "--package", "lunarlight-wit", "--no-run", "--test", "vectors"], "test", "vectors");
const composed = join(dirname(component), "lunarlight_vectors.wasm");
execFileSync("wac", ["plug", vectors, "--plug", component, "--output", composed], { stdio: OUT });

// The vectors are read below the repository's root, by the paths the runners were built with. What they read
// is all the suite may reach of the host. Neither build is optimised in full, and a value as deep as an engine
// reads one takes more of its stack than the half MiB wasmtime gives by itself.
const run = ["run", "-W", "max-wasm-stack=4194304", "--dir", `${root}::${root}`];
try {
  execFileSync("wasmtime", [...run, composed], { stdio: OUT });
} catch (failed) {
  each();
  throw failed;
}
console.log("it conforms");

// Runs each test in an instance of its own, and names those that fail: a panic ends the instance it is in, so
// the run of them all tells of the first alone, and without its words.
function each() {
  const compiled = `${composed}.cwasm`;
  execFileSync("wasmtime", ["compile", "--output", compiled, composed], { stdio: OUT });
  const alone = [...run, "--allow-precompiled", compiled];
  const listed = execFileSync("wasmtime", [...alone, "--list", "--format", "terse"], { encoding: "utf8" });
  const names = listed.split("\n").filter((line) => line.endsWith(": test"));
  for (const name of names.map((line) => line.slice(0, -": test".length))) {
    try {
      execFileSync("wasmtime", [...alone, name, "--exact", "--nocapture"], { stdio: "pipe" });
    } catch (failed) {
      console.error(`${name} fails:\n${failed.stderr}`);
    }
  }
}
