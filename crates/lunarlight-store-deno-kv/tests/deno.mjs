// Builds the suite into a module for Deno, runs it over a store in memory, and
// prints what it says.
//
// The wasm-bindgen on the PATH must be the version in Cargo.lock, and says so where
// it is not.
import { Buffer } from "node:buffer";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * A store that stands in for Deno KV, as a host other than Deno may, whose
 * versionstamps are counted from "1": the store asks about each as it was given.
 */
function counting() {
  const bytes = (part) => (typeof part === "string" ? Buffer.from(part) : part);
  // Bytes come before text, a part before one it begins, and a key before a
  // longer one it begins.
  const order = (one, other) => {
    for (let at = 0; at < Math.min(one.length, other.length); at++) {
      const texts = Number(typeof one[at] === "string") - Number(typeof other[at] === "string");
      const apart = texts || Buffer.compare(bytes(one[at]), bytes(other[at]));
      if (apart) return apart;
    }
    return one.length - other.length;
  };
  const items = new Map();
  let count = 0;
  const id = (key) => JSON.stringify(key);
  const under = (prefix, key) => key.length > prefix.length && prefix.every((part, at) => key[at] === part);
  const current = (options) => {
    if (options?.consistency !== "strong") throw new Error("it asks for a read that may be old");
  };
  return {
    async get(key, options) {
      current(options);
      return items.get(id(key)) ?? { key, value: null, versionstamp: null };
    },
    list({ prefix, start }, options) {
      current(options);
      if (start && !under(prefix, start)) throw new TypeError("a start that is not under the prefix");
      const found = [...items.values()]
        .filter((item) => under(prefix, item.key) && (!start || order(item.key, start) >= 0))
        .sort((one, other) => order(one.key, other.key))
        .slice(0, options.limit);
      return {
        async next() {
          return found.length ? { done: false, value: found.shift() } : { done: true, value: undefined };
        },
      };
    },
    atomic() {
      const checks = [];
      const writes = [];
      return {
        check(check) {
          checks.push(check);
          return this;
        },
        set(key, value) {
          writes.push([key, value]);
          return this;
        },
        delete(key) {
          writes.push([key, null]);
          return this;
        },
        async commit() {
          const held = ({ key, versionstamp }) => (items.get(id(key))?.versionstamp ?? null) === versionstamp;
          if (!checks.every(held)) return { ok: false };
          const versionstamp = String(++count);
          for (const [key, value] of writes) {
            if (value === null) items.delete(id(key));
            else items.set(id(key), { key, value, versionstamp });
          }
          return { ok: true, versionstamp };
        },
      };
    },
  };
}

/** `kv`, with a count of the entries its lists have handed over. */
function watched(kv) {
  let handed = 0;
  const opened = {
    get: (key, options) => kv.get(key, options),
    atomic: () => kv.atomic(),
    list(selector, options) {
      const entries = kv.list(selector, options);
      return {
        async next() {
          const next = await entries.next();
          if (!next.done) handed++;
          return next;
        },
      };
    },
  };
  return { opened, handed: () => String(handed) };
}

const built = execFileSync(
  "cargo",
  ["build", "--example", "deno_kv_suite", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*deno_kv_suite\.wasm"/)[0]);

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", wasm]);
  const { conformance, initSync, longer_keys, paged_on, pages, refusals, respelled } = await import(pathToFileURL(join(out, "suite.js")));
  initSync({ module: readFileSync(join(out, "suite_bg.wasm")) });

  using kv = await Deno.openKv(":memory:");
  console.log(await conformance(kv, counting()));
  const upper = await respelled(kv);
  if (upper !== "not held") console.log(upper);
  for (const { opened, handed } of [watched(kv), watched(counting())]) {
    const alone = await pages(opened, handed);
    if (alone !== "alone") console.log(alone);
  }

  // A store writes no key of more than 512 bytes, and Deno none of more than
  // 2048, of which five are the `a` and what it writes beside each part.
  for (const longer of [600, 2043]) {
    await kv.set(["a", "k".repeat(longer)], new TextEncoder().encode("left"));
    const held = await longer_keys(kv, longer);
    if (held !== "held") console.log(longer, held);
  }

  using other = await Deno.openKv(":memory:");
  await other.set(["other"], "text");
  const expected = [
    /Refused.*larger than the 65536 bytes/,
    /Refused.*a value is no bytes/,
    /Refused.*a value is no bytes/,
    /^None$/,
    /Refused.*larger than the 65536 bytes/,
    /^Ok\(Moved \{ place: 0, /,
  ];
  const told = await refusals(other);
  if (!expected.every((pattern, at) => pattern.test(told[at]))) console.log(told);
  await other.delete(["other"]);
  await other.set([1], new Uint8Array());
  const key = (await refusals(other))[2];
  if (!/Refused.*a key has a part that is no text/.test(key)) console.log(key);

  // The first key there can be after ["apart", "a"], which is another program's:
  // a page from there on says so, and does not pass it over.
  await other.set(["apart", "a"], new Uint8Array());
  await other.set(["apart", "b"], new Uint8Array());
  const on = await paged_on(other);
  if (on !== 'Ok([["apart", "b"]])') console.log(on);
  await other.set(["apart", "a", new Uint8Array()], new Uint8Array());
  const strange = await paged_on(other);
  if (!/Refused.*a key has a part that is no text/.test(strange)) console.log(strange);
} finally {
  rmSync(out, { recursive: true });
}
