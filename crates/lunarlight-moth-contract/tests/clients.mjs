// Writes the client a test hands it, in Python, PHP or TypeScript, to a directory of
// its own in the directory it is given, has the language's own program compile every
// file of it, and runs the language's round trip in tests/clients/ over it. It prints
// `it conforms` where each did as it should, and what went wrong where one did not.
//
// The arguments are the directory, `python`, `php` or `typescript`, the round trip's
// name, and the client's files as a JSON array of objects of a `path` and a `text`.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const [, , directory, language, name, written] = process.argv;
const files = JSON.parse(written);

// The program, how it compiles a file and runs the round trip, how the round trip's
// name ends, and where the files go: a Python client is a package, which the round trip imports by
// its directory's name. Node strips a TypeScript file's types as it reads it, but
// `node --check` of Node 24 reads a `.ts` file as JavaScript, so a TypeScript file is
// compiled by stripping its types, which refuses a file that is not TypeScript.
const STRIPPED = [
  'const { readFileSync } = require("node:fs");',
  'require("node:module").stripTypeScriptTypes(readFileSync(process.argv[1], "utf8"));',
].join(" ");
const LANGUAGES = {
  python: {
    program: "python3",
    compiles: (file) => ["-I", "-m", "py_compile", file],
    runs: (trip, home) => ["-I", trip, home],
    ending: "py",
    within: "contract",
  },
  php: {
    program: "php",
    compiles: (file) => ["-l", file],
    runs: (trip, home) => [trip, home],
    ending: "php",
    within: "",
  },
  typescript: {
    program: "node",
    compiles: (file) => ["--no-warnings", "-e", STRIPPED, file],
    runs: (trip, home) => [trip, home],
    ending: "mjs",
    within: "",
  },
};
const { program, compiles, runs, ending, within } = LANGUAGES[language];

const failed = [];

// What `program` wrote to its standard output, run with `args`; where it failed,
// what it wrote is kept among what went wrong, and nothing is answered.
function run(args) {
  try {
    return execFileSync(program, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  } catch (error) {
    failed.push(`${program} ${args.join(" ")}:\n${error.stdout ?? ""}${error.stderr ?? error.message}`);
    return "";
  }
}

const home = mkdtempSync(join(directory, `client-${language}-`));
try {
  const root = join(home, within);
  for (const { path, text } of files) {
    const file = join(root, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  for (const { path } of files) {
    run(compiles(join(root, path)));
  }
  const said = run(runs(join(import.meta.dirname, "clients", `${name}.${ending}`), home)).trim();
  if (said !== "it conforms" && failed.length === 0) {
    failed.push(`the round trip said ${JSON.stringify(said)}`);
  }
} finally {
  rmSync(home, { recursive: true, force: true });
}

if (failed.length === 0) {
  console.log("it conforms");
} else {
  console.log("it does not conform");
  console.error(failed.join("\n"));
}
