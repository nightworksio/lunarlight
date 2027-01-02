// Builds the module once per engine, holds each build to its budget and runs
// its engine's vectors through it (bindings/wasm/vectors.sh), and writes
// that the suite conforms where every build passed. What vectors.sh says goes
// to stderr, which the test shows where it failed.
//
// Then what no vector asks of a build: of the one with webhook-id-token, the
// names of the vendors, which are the TypeScript package's, and what an ID
// token openid checked says, which is the token's own, the instant until
// which it is accepted, and that a store that forgets it as a delivery is
// answered, which is asked to keep it no longer than there are instants; of
// the one with redact, the engines it names and
// each spelling of a value, which are the TypeScript package's, which known
// values it looks for nowhere, that how values are held is not set once one
// is learned, and that none is held until what is no time; and of the one with webhook-sign, the headers a signed vector
// expects.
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
  const { token, now, ...rules } = vector.input;
  const request = JSON.stringify({ ...rules, now: instant(now), token: 0 });
  const payload = JSON.parse(Buffer.from(token.split(".")[1], "base64url").toString());
  const checked = glue.openidCheck(request, [token]);
  const claim = checked.claim("sub");
  if (claim !== payload.sub) failures.push(`the token's sub is ${JSON.stringify(claim)}, not ${payload.sub}`);
  const said = checked.said();
  const { issuer, subject } = JSON.parse(said);
  if (issuer !== payload.iss || subject !== payload.sub) failures.push(`the token says ${said}`);
  if (checked.id() !== vector.expect.ok.id) failures.push(`the token is ${checked.id()}`);
  // Its expiry with the leeway the rules leave at a minute.
  const until = (payload.exp + 60) * 1000;
  if (checked.until() !== until) failures.push(`the token is accepted until ${checked.until()}, not ${until}`);
  const proven = JSON.parse(checked.verified().proven());
  if (proven.scheme !== "openid" || proven.id !== checked.id() || proven.until?.milliseconds !== until) {
    failures.push(`the token taken once proves ${JSON.stringify(proven)}`);
  }
  const algorithms = ["ES256", "HS256", "none", ""].filter((name) => glue.openidIsAlgorithm(name));
  if (algorithms.join() !== "ES256") failures.push(`a token may be signed with ${JSON.stringify(algorithms)}`);
  // A store forgets a delivery with no answer of its own, and the release is done.
  const question = glue.release(checked.verified());
  const { call, id } = JSON.parse(question.asks());
  if (call !== "release" || id !== checked.id()) failures.push(`a release asks the store for ${call} of ${id}`);
  const next = question.answer(JSON.stringify({ ok: null }));
  if (next !== undefined) failures.push(`a release a store answered asks for more: ${next.asks()}`);
  failures.push(...keptBy(glue, checked.verified()), ...refusedBy(glue));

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
  const { key, body, at, ...asked } = signed.input.sign;
  const headers = signing.sign(JSON.stringify({ ...asked, at: instant(at), key: { secret: 0 } }), new TextEncoder().encode(body), [key.secret]);
  if (headers !== JSON.stringify(signed.expect.ok)) failures.push(`a vector is signed with ${headers}`);
  return failures;
}

/** The instant `text` writes in RFC 3339, as JSON hands one to the module. */
function instant(text) {
  return { milliseconds: new Date(text).getTime() };
}

/** Until when the build with webhook-id-token asks a store to keep the delivery `verified`, a line for each that is
 * wrong: a time past the last instant there is is that one, and no time is refused. */
function keptBy(glue, verified) {
  const failures = [];
  for (const [until, kept] of [
    [8.64e15, 253402207200999],
    [4102444800000.5, 4102444800001],
  ]) {
    const asked = JSON.parse(glue.once(verified, until).asks());
    if (asked.until?.milliseconds !== kept) failures.push(`until ${until} is kept until ${JSON.stringify(asked.until)}`);
  }
  const refused = thrownBy(() => glue.once(verified, Number.NaN));
  if (refused?.kind !== "request") failures.push(`a delivery kept until no time is ${JSON.stringify(refused?.kind)}`);
  return failures;
}

/** What a refusal the build with webhook-id-token throws says in no language, a line for each that is wrong:
 * the id of its message and its arguments, where an error said in words alone says nothing. */
function refusedBy(glue) {
  const failures = [];
  const vector = JSON.parse(
    readFileSync(join(root, "vectors/openid/check/another-issuer.json"), "utf8").replaceAll("<>", ""),
  );
  const { token, now, ...rules } = vector.input;
  const request = JSON.stringify({ ...rules, now: instant(now), token: 0 });
  const refused = thrownBy(() => glue.openidCheck(request, [token]));
  const said = JSON.stringify(refused?.said);
  if (said !== JSON.stringify({ id: "openid.refused.wrong_issuer", arguments: {} })) {
    failures.push(`a token of another issuer says ${said}`);
  }
  const unread = thrownBy(() => glue.openidCheck("{", [token]));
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
  const keeping = {
    keep: (learned) => learned.keep("held for a while", undefined, Number.NaN),
    keepUntil: (learned) => learned.keepUntil("held for a while", undefined, Number.NaN),
    sent: (learned) => learned.sent('[{"secret":0}]', ["held for a while"], [undefined], [Number.NaN]),
    "sent with a date": (learned) => learned.sent('[{"secret":0}]', ["held for a while"], [undefined], [new Date()]),
  };
  for (const [name, keep] of Object.entries(keeping)) {
    const refused = thrownBy(() => keep(new glue.Learned("{}", 8, [], [])));
    if (refused?.kind !== "request") failures.push(`${name} until no time is ${JSON.stringify(refused?.kind)}`);
  }
  for (const seconds of [-1, Number.NaN]) {
    for (const name of ["margin", "retained"]) {
      const refused = thrownBy(() => new glue.Learned("{}", 8, [], [])[name](seconds));
      if (refused?.kind !== "request") failures.push(`${name} of ${seconds} is ${JSON.stringify(refused?.kind)}`);
    }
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
