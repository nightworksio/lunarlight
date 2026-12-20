// Builds the checks into a component, serves it with Spin, and prints what the
// component says of them and what the model server was sent.
//
// Spin runs no model here: its runtime configuration sends each inference to a
// server of the test's own, as `[llm_compute] type = "remote_http"` does. Spin posts
// `{ model, prompt, options }` to `<url>/infer` with `authorization: bearer <token>`,
// the options in camel case, and reads `{ text, usage }` back, the counts in camel
// case too (spin's crates/llm-remote-http, src/default.rs, at the version
// .github/tools.json pins).
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer as createNetServer } from "node:net";
import { createServer } from "node:http";
import { join } from "node:path";

const TOKEN = "a-token-of-the-test";
const ANSWERED = 'Here it is: {"priority":"high"} I hope it helps.';
const USAGE = { promptTokenCount: 12, generatedTokenCount: 5 };

// What each model is sent, as the adapter writes it: Spin's own sampling, and the
// caller's at the ask's temperature.
const SPIN = { maxTokens: 48, repeatPenalty: 1.1, repeatPenaltyLastNTokenCount: 64, temperature: 0.8, topK: 40, topP: 0.9 };
const OPTIONS = {
  "llama2-chat": SPIN,
  "llama2-sampled": { maxTokens: 48, repeatPenalty: 1, repeatPenaltyLastNTokenCount: 8, temperature: 0.5, topK: 5, topP: 0.5 },
  "llama2-rambles": SPIN,
  "llama2-broken": SPIN,
};

// Whether `sent` is `wanted` as Spin carries it: each number an f32, which Spin
// writes as the f64 it widens to, so 1.1 is sent as 1.100000023841858.
const carried = (sent, wanted) =>
  wanted !== undefined &&
  Object.keys(sent).length === Object.keys(wanted).length &&
  Object.entries(wanted).every(([key, value]) => sent[key] === Math.fround(value));

const built = execFileSync(
  "cargo",
  ["build", "--example", "llm_spin_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*llm_spin_component\.wasm"/)[0]);

const failures = [];
const sent = new Set();
const server = createServer((request, response) => {
  let body = "";
  request.on("data", (part) => (body += part));
  request.on("end", () => {
    const asked = JSON.parse(body);
    sent.add(asked.model);
    if (request.method !== "POST" || request.url !== "/infer") failures.push(`Spin asked ${request.method} ${request.url}`);
    if (request.headers.authorization !== `bearer ${TOKEN}`) failures.push(`${asked.model} was sent without the token`);
    if (!carried(asked.options, OPTIONS[asked.model])) {
      failures.push(`${asked.model} was sent ${JSON.stringify(asked.options)}, not ${JSON.stringify(OPTIONS[asked.model])}`);
    }
    if (!asked.prompt.includes("JSON Schema") || !asked.prompt.endsWith("\n\nThe site is down.")) {
      failures.push(`${asked.model} was sent the prompt ${JSON.stringify(asked.prompt)}`);
    }
    if (asked.model === "llama2-broken") {
      response.writeHead(500).end("the model server fell over");
      return;
    }
    const text = asked.model === "llama2-rambles" ? "I cannot help with that." : ANSWERED;
    response.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ text, usage: USAGE }));
  });
});
await new Promise((listening) => server.listen(0, "127.0.0.1", listening));

// Spin keeps its state in `.spin` beside the manifest, so an application in a
// directory of its own starts with none.
const home = mkdtempSync(join(process.argv[2], "spin-"));
copyFileSync(wasm, join(home, "checks.wasm"));
writeFileSync(
  join(home, "spin.toml"),
  `spin_manifest_version = 2

[application]
name = "lunarlight-llm-spin-checks"
version = "0.0.0"

[[trigger.http]]
route = "/..."
component = "checks"

[component.checks]
source = "checks.wasm"
ai_models = ${JSON.stringify(Object.keys(OPTIONS))}
`,
);
writeFileSync(
  join(home, "runtime-config.toml"),
  `[llm_compute]
type = "remote_http"
url = "http://127.0.0.1:${server.address().port}"
auth_token = "${TOKEN}"
`,
);

// A port that is free, which Spin is then told to listen on.
const port = await new Promise((found, failed) => {
  const probe = createNetServer();
  probe.on("error", failed);
  probe.listen(0, "127.0.0.1", () => {
    const { port } = probe.address();
    probe.close(() => found(port));
  });
});

const host = spawn("spin", ["up", "--listen", `127.0.0.1:${port}`, "--runtime-config-file", "runtime-config.toml"], {
  cwd: home,
  stdio: ["ignore", "ignore", "inherit"],
});
try {
  const gone = new Promise((_, failed) => {
    host.on("error", failed);
    host.on("exit", (code) => failed(new Error(`spin ended with ${code}`)));
  });
  // Spin does not say when it listens in a way that is the same in every version,
  // so it is asked until it answers.
  const listening = async () => {
    for (let tried = 0; tried < 300; tried++) {
      try {
        return await (await fetch(`http://127.0.0.1:${port}/`)).text();
      } catch {
        await new Promise((waited) => setTimeout(waited, 200));
      }
    }
    throw new Error("spin did not listen within a minute");
  };
  const said = await Promise.race([listening(), gone]);
  // The model the manifest does not name is refused by Spin before the server.
  for (const model of Object.keys(OPTIONS)) {
    if (!sent.has(model)) failures.push(`${model} was never sent to the server`);
  }
  if (sent.has("llama2-forbidden")) failures.push("llama2-forbidden was sent to the server");
  console.log(failures.length === 0 ? said : [said, ...failures].join("\n"));
} finally {
  host.kill();
  server.close();
  rmSync(home, { recursive: true, force: true });
}
