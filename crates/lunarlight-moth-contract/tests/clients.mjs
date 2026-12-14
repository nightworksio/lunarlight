// Writes the client a test hands it, in Python or PHP, to a directory of its own in
// the directory it is given, has the language's own program compile every file of it,
// and runs the language's round trip in tests/clients/ over it. It prints
// `it conforms` where each did as it should, and what went wrong where one did not.
//
// The arguments are the directory, `python` or `php`, and the client's files as a
// JSON array of objects of a `path` and a `text`.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const [, , directory, language, written] = process.argv;
const files = JSON.parse(written);

// The program, how it compiles a file, and where the files go: a Python client is a
// package, which the round trip imports by its directory's name.
const LANGUAGES = {
  python: { program: "python3", compiles: (file) => ["-I", "-m", "py_compile", file], within: "contract" },
  php: { program: "php", compiles: (file) => ["-l", file], within: "" },
};
const { program, compiles, within } = LANGUAGES[language];
const extension = language === "python" ? "py" : "php";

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
  const trip = join(import.meta.dirname, "clients", `round_trip.${extension}`);
  const said = run(language === "python" ? ["-I", trip, home] : [trip, home]).trim();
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
