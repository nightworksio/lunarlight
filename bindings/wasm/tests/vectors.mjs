// Builds the module once per engine, holds each build to its budget and runs
// its engine's vectors through it (bindings/wasm/vectors.sh), and writes
// that the suite conforms where every build passed. What vectors.sh says goes
// to stderr, which the test shows where it failed.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../vectors.sh", import.meta.url));
const ran = spawnSync(script, { stdio: ["ignore", 2, 2] });
if (ran.error) throw ran.error;
if (ran.status === 0) {
  console.log("it conforms");
} else {
  process.exitCode = 1;
}
