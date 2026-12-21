// The canvas client in TypeScript with open types: the answers it takes that its
// contract does not name, and those it refuses all the same.
import assert from "node:assert/strict";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const { Client, ClientError } = await import(pathToFileURL(join(process.argv[2], "client.ts")).href);

const TAKEN = [
  { tone: "calm", shapes: [{ kind: "circle", radius: 2.5 }], reach: "all" },
  { tone: "calm", shapes: [], reach: { only: ["a"] } },
  { tone: "odd", shapes: [{ kind: "star", points: { n: 5 } }], reach: "some" },
  { tone: "calm", shapes: [], reach: { except: ["a"] } },
];
const REFUSED = [
  { tone: 1, shapes: [] },
  { tone: "calm", shapes: [{ kind: "circle" }] },
  { tone: "calm", shapes: [{ kind: 1 }] },
  { tone: "calm", shapes: [{ points: 5 }] },
  { tone: "calm", shapes: ["star"] },
  { tone: "calm", shapes: [], reach: { only: 1 } },
  { tone: "calm", shapes: [], reach: { except: 1, but: 2 } },
  { tone: "calm", shapes: [], reach: 3 },
  { tone: "calm", shapes: [], reach: [3] },
];
const answers = [...TAKEN, ...REFUSED].map((answer) => [200, JSON.stringify(answer)]);
answers.push(
  [200, '{"width": 2, "ink": "red"}'],
  [200, '{"gap": 3}'],
  [200, '{"width": 2}'],
  [200, '{"font-size": 12}'],
  [200, '{"line-height": {"gap": 2}}'],
  [200, '{"font-size": "big"}'],
);
const sent = [];
async function fetch(_input, init) {
  sent.push(init.body);
  const [status, body] = answers.shift() ?? [204, null];
  return new Response(body, { status });
}
const client = new Client("https://service.test", fetch);

const canvases = [];
for (const taken of TAKEN) {
  canvases.push(await client.showCanvas());
  assert.deepEqual(canvases.at(-1), taken);
}
for (const refused of REFUSED) {
  await assert.rejects(client.showCanvas(), (error) => error instanceof ClientError, JSON.stringify(refused));
}
assert.deepEqual(await client.showMark(), { width: 2, ink: "red" });
assert.deepEqual(await client.showMark(), { gap: 3 });
await assert.rejects(client.showMark(), ClientError);
assert.deepEqual(await client.showSetting(), { "font-size": 12 });
assert.deepEqual(await client.showSetting(), { "line-height": { gap: 2 } });
await assert.rejects(client.showSetting(), ClientError);
await client.set({ "font-family": "serif" });
assert.deepEqual(JSON.parse(sent.at(-1)), { "font-family": "serif" });
for (const [at, canvas] of canvases.entries()) {
  await client.hangCanvas(canvas);
  assert.deepEqual(JSON.parse(sent.at(-1)), TAKEN[at]);
}

console.log("it conforms");
