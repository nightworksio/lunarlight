// Builds the module once per engine, holds each build to its budget and runs
// its engine's vectors through it (bindings/wasm/vectors.sh), and writes
// that the suite conforms where every build passed. What vectors.sh says goes
// to stderr, which the test shows where it failed.
//
// Then what no vector asks of the build with webhook-id-token: the names of
// the vendors, which are the TypeScript package's, and a claim of an ID token
// it checked, which is the token's own.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const script = fileURLToPath(new URL("../vectors.sh", import.meta.url));
const ran = spawnSync(script, { stdio: ["ignore", 2, 2] });
if (ran.error) throw ran.error;

const failed = ran.status === 0 ? await unvectored() : ["a build failed its vectors or its budget"];
if (failed.length === 0) {
  console.log("it conforms");
} else {
  for (const failure of failed) console.error(failure);
  process.exitCode = 1;
}

/** What the build with webhook-id-token answers that no vector asks, a line for each that is wrong. */
async function unvectored() {
  const failures = [];
  // build.sh writes it below the target directory, read from the repository's root.
  const built = join(resolve(root, process.env.CARGO_TARGET_DIR ?? "target"), "wasm-bindgen", "webhook-id-token");
  const glue = await import(pathToFileURL(join(built, "engines.js")).href);
  glue.initSync({ module: readFileSync(join(built, "engines_bg.wasm")) });

  const catalogue = await import(pathToFileURL(join(root, "packages/ts/webhook/dist/catalogue.js")).href);
  const inOrder = (names) => JSON.stringify([...names].sort((one, other) => one.localeCompare(other)));
  const named = inOrder(JSON.parse(glue.vendors()));
  const expected = inOrder(catalogue.vendors);
  if (named !== expected) failures.push(`the vendors are ${named}, not ${expected}`);

  const vector = JSON.parse(
    readFileSync(join(root, "vectors/webhook/id-token/accepted-with-ed25519.json"), "utf8").replaceAll("<>", ""),
  );
  const { token, ...rules } = vector.input.id_token;
  const request = JSON.stringify({ ...rules, token: 0, now: vector.input.now });
  const payload = JSON.parse(Buffer.from(token.split(".")[1], "base64url").toString());
  const checked = glue.checkIdToken(request, [token]);
  const claim = checked.claim("sub");
  if (claim !== payload.sub) failures.push(`the token's sub is ${JSON.stringify(claim)}, not ${payload.sub}`);
  return failures;
}
