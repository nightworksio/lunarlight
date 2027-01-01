// Builds the suite into a component, serves it with wasmtime, and prints what it says.
import { execFileSync, spawn } from "node:child_process";
import { join } from "node:path";

import { served } from "../../lunarlight-egress/tests/hosted/service.mjs";

const built = execFileSync(
  "cargo",
  ["build", "--example", "egress_wasi_component", "--target", "wasm32-wasip2", "--message-format", "json"],
  { cwd: join(import.meta.dirname, ".."), encoding: "utf8", maxBuffer: 2 ** 30, stdio: ["ignore", "pipe", "inherit"] },
);
const wasm = JSON.parse(built.match(/"[^"]*egress_wasi_component\.wasm"/)[0]);

const service = await served();
// The on-demand allocator, since the pooling one `serve` takes by default maps its pool of stacks,
// some 2 GiB, before any request, which a bound of the memory a test may write refuses
// (.github/scripts/bounded.sh); one request needs no pool.
const host = spawn("wasmtime", ["serve", "-Scli", "-Opooling-allocator=n", "--addr", "127.0.0.1:0", wasm], {
  stdio: ["ignore", "ignore", "pipe"],
});
try {
  // It says where it listens, and after that what the component prints.
  const listening = new Promise((found, failed) => {
    let said = "";
    host.on("error", failed);
    host.on("exit", () => failed(new Error(said)));
    host.stderr.on("data", (part) => {
      process.stderr.write(part);
      said += part;
      const url = /http:\/\/[\d.]+:\d+\//.exec(said);
      if (url) found(url[0]);
    });
  });
  // The suite answers within seconds, so one that reads a body without end is given up on, and
  // said to have failed before whoever runs this gives up on it.
  const answer = await fetch(`${await listening}?${service.url}`, { signal: AbortSignal.timeout(60_000) });
  console.log(await answer.text());
} finally {
  host.kill();
  service.end();
}
