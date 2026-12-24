// Builds the suites into a component, serves it with Spin over a store and a database
// of its own in the directory it is given, and prints what the component says of a
// suite, or which race went wrong.
//
// Of the key-value store, several requests at once make a key that never was, replace
// its value, delete or replace it, and make it again, and each race has one winner.
// Of the SQL database, with `sql` after the directory, several requests at once each
// count one more in a row, and none of the counts is lost. With `postgres` in its
// place, the same is asked of the Postgres server at the address
// `LUNARLIGHT_TEST_POSTGRES` holds, which the component is given in its manifest.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { started } from "../../lunarlight-testkit/node/ports.mjs";

// How many races of each kind, and how many writers in each.
const ROUNDS = 40;
const RACERS = 8;

// Which suite is run: the key-value store's, or with `sql` or `postgres` that SQL
// database's.
const MODE = process.argv[3] ?? "";
const SQL = MODE === "sql" || MODE === "postgres";

// What the manifest gives the component of the Postgres server: the address, and
// leave to reach it at its host and port, 5432 unless the address says another.
let server = "";
if (MODE === "postgres") {
  const address = process.env.LUNARLIGHT_TEST_POSTGRES;
  if (!address) throw new Error("LUNARLIGHT_TEST_POSTGRES is not set");
  const { hostname, port } = new URL(address);
  server = `allowed_outbound_hosts = [${JSON.stringify(`postgres://${hostname}:${port || 5432}`)}]
environment = { LUNARLIGHT_TEST_POSTGRES = ${JSON.stringify(address)} }
`;
}

const built = execFileSync(
  "cargo",
  ["build", "--example", "store_spin_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*store_spin_component\.wasm"/)[0]);

// Spin keeps the store and the database `default` in `.spin` beside the manifest, so an
// application in a directory of its own starts with empty ones, each time Spin is
// started.
const homes = [];
const home = () => {
  const made = mkdtempSync(join(process.argv[2], "spin-"));
  homes.push(made);
  copyFileSync(wasm, join(made, "suite.wasm"));
  writeFileSync(
    join(made, "spin.toml"),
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
sqlite_databases = ["default"]
${server}`,
  );
  return made;
};

// What the component on `port` answers the query `query`.
const asked = async (port, query) => (await fetch(`http://127.0.0.1:${port}/?${query}`)).text();

let host;
try {
  // Spin is told the port it listens on, and its first answer is what the component
  // says of the suite.
  const up = await started(
    (port) => spawn("spin", ["up", "--listen", `127.0.0.1:${port}`], { cwd: home(), stdio: ["ignore", "ignore", "inherit"] }),
    (port) => asked(port, MODE),
  );
  host = up.host;
  const suite = up.first;
  const ask = (query) => asked(up.port, query);

  const failures = [];
  if (SQL) {
    // Every request counts one more in a transaction of its own, and the count is
    // then how many there were.
    const made = await ask(`${MODE}=made`);
    if (made !== "made") failures.push(`the row that counts was not made: ${made}`);
    const requests = ROUNDS * RACERS;
    const counted = await Promise.all(Array.from({ length: requests }, () => ask(`${MODE}=counted`)));
    failures.push(...new Set(counted.filter((answer) => answer !== "counted")));
    const count = await ask(`${MODE}=read`);
    if (count !== String(requests)) failures.push(`the count is ${count} after ${requests} requests that each counted one`);
  } else {
    // The versionstamp of the one of the writers sent at once that won, where one did
    // and the key is then at what it wrote, or was deleted by it. Anything else is
    // written down as a failure.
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
  }
  console.log(failures.length === 0 ? suite : failures.join("\n"));
} finally {
  host?.kill();
  for (const made of homes) rmSync(made, { recursive: true, force: true });
}
