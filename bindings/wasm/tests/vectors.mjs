// Builds the module once per engine, holds each build to its budget and runs
// its engine's vectors through it (bindings/wasm/vectors.sh), and writes
// that the suite conforms where every build passed. What vectors.sh says goes
// to stderr, which the test shows where it failed.
//
// Then what no vector asks of a build: of the one with webhook-id-token, the
// names of the vendors, which are the TypeScript package's, and what an ID
// token openid checked says, which is the token's own, the instant until
// which it is accepted, and that a store that forgets it as a delivery is
// answered; of the one with redact, the engines it names and
// each spelling of a value, which are the TypeScript package's, which known
// values it looks for nowhere, and that how values are held is not set once one
// is learned; of the one with webhook-sign, the headers a signed vector
// expects; and of the one with auth, what the TypeScript packages answer with their own code: a
// token's hash, and a relying party's configuration, a record and a
// ceremony, each as its vectors expect.
import { spawnSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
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

/** The glue of the build with `features`, which build.sh writes below the target directory. */
async function loaded(features) {
  const built = join(resolve(root, process.env.CARGO_TARGET_DIR ?? "target"), "wasm-bindgen", features);
  const glue = await import(pathToFileURL(join(built, "engines.js")).href);
  glue.initSync({ module: readFileSync(join(built, "engines_bg.wasm")) });
  return glue;
}

/** What the builds answer that no vector asks, a line for each that is wrong. */
async function unvectored() {
  const failures = [];
  const glue = await loaded("webhook-id-token");

  const catalogue = await import(pathToFileURL(join(root, "packages/ts/webhook/dist/catalogue.js")).href);
  const inOrder = (names) => JSON.stringify([...names].sort((one, other) => one.localeCompare(other)));
  const named = inOrder(JSON.parse(glue.vendors()));
  const expected = inOrder(catalogue.vendors);
  if (named !== expected) failures.push(`the vendors are ${named}, not ${expected}`);

  const vector = JSON.parse(
    readFileSync(join(root, "vectors/openid/check/accepted-with-ed25519.json"), "utf8").replaceAll("<>", ""),
  );
  const { token, ...rules } = vector.input;
  const request = JSON.stringify({ ...rules, token: 0 });
  const payload = JSON.parse(Buffer.from(token.split(".")[1], "base64url").toString());
  const checked = glue.openidCheck(request, [token]);
  const claim = checked.claim("sub");
  if (claim !== payload.sub) failures.push(`the token's sub is ${JSON.stringify(claim)}, not ${payload.sub}`);
  const said = checked.said();
  const { issuer, subject } = JSON.parse(said);
  if (issuer !== payload.iss || subject !== payload.sub) failures.push(`the token says ${said}`);
  if (checked.id() !== vector.expect.ok.id) failures.push(`the token is ${checked.id()}`);
  // Its expiry with the leeway the rules leave at a minute.
  const until = new Date((payload.exp + 60) * 1000).toISOString().replace(".000Z", "Z");
  if (checked.until() !== until) failures.push(`the token is accepted until ${checked.until()}, not ${until}`);
  const proven = JSON.parse(checked.verified().proven());
  if (proven.scheme !== "openid" || proven.id !== checked.id() || proven.until !== until) {
    failures.push(`the token taken once proves ${JSON.stringify(proven)}`);
  }
  // A store forgets a delivery with no answer of its own, and the release is done.
  const forgotten = await glue.release(checked.verified(), { release: () => Promise.resolve(undefined) }).then(
    () => "",
    String,
  );
  if (forgotten !== "") failures.push(`a release a store answered was refused: ${forgotten}`);
  failures.push(...refusedBy(glue));

  const redacting = await loaded("redact");
  const version = /^version = "([^"]+)"/m.exec(readFileSync(join(root, "Cargo.toml"), "utf8"))?.[1];
  const versions = redacting.versions();
  if (versions !== JSON.stringify({ redact: version })) failures.push(`the build with redact names ${versions}`);
  const redact = await import(pathToFileURL(join(root, "packages/ts/redact/dist/index.js")).href);
  for (const spelling of redact.SPELLINGS) {
    const spelled = redacting.spelled(spelling, "a b/c", undefined);
    const expected = redact.spelled("a b/c", spelling);
    if (spelled !== expected) failures.push(`"a b/c" spelled ${spelling} is ${spelled}, not ${expected}`);
  }

  failures.push(...learnedBy(redacting));

  const signing = await loaded("webhook-sign");
  const signed = JSON.parse(readFileSync(join(root, "vectors/webhook/sign/accepted.json"), "utf8"));
  const { key, body, ...asked } = signed.input.sign;
  const headers = signing.sign(JSON.stringify({ ...asked, key: { secret: 0 } }), new TextEncoder().encode(body), [key.secret]);
  if (headers !== JSON.stringify(signed.expect.ok)) failures.push(`a vector is signed with ${headers}`);

  failures.push(...(await signIn()));
  return failures;
}

/** What a refusal the build with webhook-id-token throws says in no language, a line for each that is wrong:
 * the id of its message and its arguments, where an error said in words alone says nothing. */
function refusedBy(glue) {
  const failures = [];
  const vector = JSON.parse(
    readFileSync(join(root, "vectors/webhook/id-token/another-issuer.json"), "utf8").replaceAll("<>", ""),
  );
  const { token, ...rules } = vector.input.id_token;
  const request = JSON.stringify({ ...rules, token: 0, now: vector.input.now });
  const refused = thrownBy(() => glue.checkIdToken(request, [token]));
  const said = JSON.stringify(refused?.said);
  if (said !== JSON.stringify({ id: "webhook.refused.wrong_issuer", arguments: {} })) {
    failures.push(`a token of another issuer says ${said}`);
  }
  const unread = thrownBy(() => glue.checkIdToken("{", [token]));
  if (unread?.kind !== "request" || unread.said !== null) {
    failures.push(`a request that cannot be read says ${JSON.stringify(unread?.said)}`);
  }
  return failures;
}

/** What the build with redact answers of the values it is given, a line for each that is wrong. */
function learnedBy(glue) {
  const failures = [];
  const rules = JSON.stringify({ known: [0, 1], shortest_known: 4 });
  const left = new glue.Redactor(rules, ["abc", "long enough"], ["SHORT", undefined]).leftOut();
  if (left !== JSON.stringify(["SHORT"])) failures.push(`the redactor looks nowhere for ${left}`);

  const setters = {
    timed: (learned) => learned.timed({ now: () => new Date() }),
    margin: (learned) => learned.margin(1),
    retained: (learned) => learned.retained(1),
    crowdedPast: (learned) => learned.crowdedPast(2),
    spelled: (learned) => learned.spelled(),
  };
  for (const [name, set] of Object.entries(setters)) {
    const learned = set(new glue.Learned("{}", 8, [], []));
    learned.keep("held for a while", undefined, undefined);
    const refused = thrownBy(() => set(learned));
    if (refused?.kind !== "request") failures.push(`${name} after the first value is ${JSON.stringify(refused?.kind)}`);
  }
  return failures;
}

/** What `call` throws, or nothing where it answers. */
function thrownBy(call) {
  try {
    call();
  } catch (error) {
    return error;
  }
  return undefined;
}

/** What the build with `auth` answers to sign-in's vectors that no TS package asks it: the token hash and
 * webauthn's configuration, record and ceremony, a line for each that is wrong. */
async function signIn() {
  const failures = [];
  const auth = await loaded("auth");
  const engines = {
    "token/hash": ({ token, ...written }) =>
      JSON.parse(auth.tokenHash(JSON.stringify({ ...written, token: { secret: 0 } }), [token])),
    "webauthn/configuration": ({ configuration }) => auth.webauthnConfiguration(configuration) ?? true,
    "webauthn/record": ({ record }) => auth.webauthnRecord(record),
    "webauthn/ceremony": ({ ceremony }) => auth.webauthnCeremony(ceremony),
  };
  for (const [directory, ask] of Object.entries(engines)) {
    const vectors = vectorsIn(directory);
    if (vectors.length === 0) failures.push(`vectors/${directory} holds no vector`);
    for (const { case: named, input, expect } of vectors) {
      const answered = outcome(() => ask(input));
      if (JSON.stringify(answered) !== JSON.stringify(expect)) {
        failures.push(`${named} is answered ${JSON.stringify(answered)}, not ${JSON.stringify(expect)}`);
      }
    }
  }
  return failures;
}

/** Every vector below `vectors/<directory>`, as it is written. */
function vectorsIn(directory) {
  const below = join(root, "vectors", directory);
  return readdirSync(below, { recursive: true })
    .filter((path) => path.endsWith(".json"))
    .sort()
    .map((path) => JSON.parse(readFileSync(join(below, path), "utf8")));
}

/** What `call` answers as a vector expects it: what it gives, or the kind of what it throws. */
function outcome(call) {
  try {
    return { ok: call() };
  } catch (error) {
    return { error: error.kind };
  }
}
