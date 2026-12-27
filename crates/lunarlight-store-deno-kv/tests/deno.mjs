// Builds the suite into a module for Deno, runs it over a store in memory, and
// prints what it says.
//
// The wasm-bindgen on the PATH must be the version in Cargo.lock, and says so where
// it is not.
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
    list({ prefix }, options) {
      current(options);
      const found = [...items.values()].filter((item) => under(prefix, item.key));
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

const built = execFileSync(
  "cargo",
  ["build", "--example", "deno_kv_suite", "--target", "wasm32-unknown-unknown", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*deno_kv_suite\.wasm"/)[0]);

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
try {
  execFileSync("wasm-bindgen", ["--target", "web", "--out-dir", out, "--out-name", "suite", wasm]);
  const { conformance, initSync, refusals, respelled } = await import(pathToFileURL(join(out, "suite.js")));
  initSync({ module: readFileSync(join(out, "suite_bg.wasm")) });

  using kv = await Deno.openKv(":memory:");
  console.log(await conformance(kv, counting()));
  const upper = await respelled(kv);
  if (upper !== "not held") console.log(upper);

  using other = await Deno.openKv(":memory:");
  await other.set(["other"], "text");
  const expected = [/Refused.*too large/, /Refused.*a value is no bytes/, /Refused.*a value is no bytes/];
  const told = await refusals(other);
  if (!expected.every((pattern, at) => pattern.test(told[at]))) console.log(told);
  await other.delete(["other"]);
  await other.set([1], new Uint8Array());
  const key = (await refusals(other))[2];
  if (!/Refused.*a key has a part that is no text/.test(key)) console.log(key);
} finally {
  rmSync(out, { recursive: true });
}
