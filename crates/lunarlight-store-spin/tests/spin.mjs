// Builds the suite into a component, serves it with Spin over a store of its own in
// the directory it is given, and prints what the component says of the suite, or
// which race did not have one winner: several requests at once make a key that never
// was, replace its value, delete or replace it, and make it again.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";

// How many races of each kind, and how many writers in each.
const ROUNDS = 40;
const RACERS = 8;

const built = execFileSync(
  "cargo",
  ["build", "--example", "spin_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*spin_component\.wasm"/)[0]);

// Spin keeps the store `default` in `.spin` beside the manifest, so an application in
// a directory of its own starts with an empty one.
const home = mkdtempSync(join(process.argv[2], "spin-"));
copyFileSync(wasm, join(home, "suite.wasm"));
writeFileSync(
  join(home, "spin.toml"),
  `spin_manifest_version = 2

[application]
name = "lunarlight-store-spin-suite"
version = "0.0.0"

[[trigger.http]]
route = "/..."
component = "suite"

[component.suite]
source = "suite.wasm"
key_value_stores = ["default"]
`,
);

// A port that is free, which Spin is then told to listen on.
const port = await new Promise((found, failed) => {
  const probe = createServer();
  probe.on("error", failed);
  probe.listen(0, "127.0.0.1", () => {
    const { port } = probe.address();
    probe.close(() => found(port));
  });
});
const url = `http://127.0.0.1:${port}/`;

const host = spawn("spin", ["up", "--listen", `127.0.0.1:${port}`], { cwd: home, stdio: ["ignore", "ignore", "inherit"] });
try {
  const gone = new Promise((_, failed) => {
    host.on("error", failed);
    host.on("exit", (code) => failed(new Error(`spin ended with ${code}`)));
  });
  const ask = async (query) => (await fetch(`${url}?${query}`)).text();
  // Spin does not say when it listens in a way that is the same in every version,
  // so it is asked until it answers.
  const listening = async () => {
    for (let tried = 0; tried < 300; tried++) {
      try {
        return await ask("");
      } catch {
        await new Promise((waited) => setTimeout(waited, 200));
      }
    }
    throw new Error("spin did not listen within a minute");
  };
  const suite = await Promise.race([listening(), gone]);

  // The versionstamp of the one of the writers sent at once that won, where one did
  // and the key is then at what it wrote, or was deleted by it. Anything else is
  // written down as a failure.
  const failures = [];
  const raced = async (race, queries, deletes) => {
    const answers = await Promise.all(queries.map(ask));
    const other = answers.find((answer) => answer !== "lost" && !answer.startsWith("won "));
    if (other !== undefined) throw new Error(`${race}: ${other}`);
    const won = queries.filter((_, writer) => answers[writer] !== "lost");
    const [name] = queries[0].split("=").slice(1);
    const there = await ask(`read=${name}`);
    const [, stamp] = (answers.find((answer) => answer !== "lost") ?? "").split(" ");
    const kept = won.length === 1 && won[0].startsWith("delete=") ? "absent" : `at ${stamp}`;
    if (won.length !== 1) failures.push(`${race}: ${won.length} of ${queries.length} writers won`);
    else if (there !== kept) failures.push(`${race}: the key is ${there} and the winner left it ${kept}`);
    return there.startsWith("at ") ? there.slice(3) : undefined;
  };
  const writers = (query) => Array.from({ length: RACERS }, () => query);

  for (let round = 0; round < ROUNDS; round++) {
    const made = await raced(`making key ${round}, which never was`, writers(`make=${round}`));
    const replaced = await raced(`replacing key ${round}`, writers(`replace=${round}=${made}`));
    const either = writers("").map((_, writer) => `${writer % 2 === 0 ? "delete" : "replace"}=${round}=${replaced}`);
    const left = await raced(`deleting or replacing key ${round}`, either);
    if (left !== undefined) await ask(`delete=${round}=${left}`);
    await raced(`making key ${round} again`, writers(`make=${round}`));
  }
  console.log(failures.length === 0 ? suite : failures.join("\n"));
} finally {
  host.kill();
  rmSync(home, { recursive: true, force: true });
}
