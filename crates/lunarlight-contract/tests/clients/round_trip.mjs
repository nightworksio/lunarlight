// The notes client in TypeScript, which node runs as it strips its types, over a
// `fetch` that answers as each call below says: what it sends, and what it reads back.
import assert from "node:assert/strict";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inspect } from "node:util";

const { Client, ClientError, IdempotencyKey } = await import(pathToFileURL(join(process.argv[2], "client.ts")).href);

const NOTE = {
  text: "hi",
  "created-at": "2026-12-14",
  owner: { id: "o 1", pinned: { text: "p" } },
  tags: ["a"],
  meta: { n: 2 },
};
const answers = [
  [200, JSON.stringify(NOTE)],
  [201, '{"text": "new"}'],
  [204, ""],
  [204, ""],
  [200, '{"kind": "square", "side": 3}'],
  [404, '{"title": "Not Found", "status": 404}'],
  [200, '{"text": 3}'],
  [200, "not JSON"],
  [200, '{"text": "hi", "owner": {"id": 1}}'],
  [200, '{"text": "hi", "meta": {"n": 2.5}}'],
  [200, '{"text": "hi", "meta": {"n": 1e20}}'],
  [200, '{"text": "hi", "meta": {"n": -9007199254740992}}'],
  [200, '{"kind": "triangle"}'],
  [200, '{"kind": "circle"}'],
  [200, '{"text": "hi", "meta": {"n": -9007199254740991}}'],
  [200, '{"text": "kept"}'],
  [202, '{"id": "o 2"}'],
  [204, ""],
  [206, '{"text": "kept"}'],
  [202, '{"text": "kept"}'],
  [200, '{"text": "found"}'],
  [200, '{"text": "found"}'],
];
const sent = [];
async function fetch(input, init) {
  sent.push([init.method, input, init.headers, init.body]);
  const [status, body, headers] = answers.shift();
  return new Response(body === "" ? null : body, { status, headers });
}
const client = new Client("https://service.test/", fetch, "s3cret");
assert.ok(!inspect(client, { showHidden: true, depth: null }).includes("s3cret"));
assert.ok(!JSON.stringify(client).includes("s3cret"));

assert.deepEqual(await client.showNote("a/b c", "2"), NOTE);
assert.deepEqual(sent[0].slice(0, 2), ["GET", "https://service.test/notes/a%2Fb%20c?version=2"]);
assert.equal(sent[0][3], undefined);
assert.equal(sent[0][2]["x-token"], "s3cret");

assert.deepEqual(await client.writeNote("yes", { text: "new" }), { text: "new" });
assert.deepEqual(sent[1].slice(0, 2), ["POST", "https://service.test/notes?draft=yes"]);
assert.equal(sent[1][2]["content-type"], "application/json");
assert.deepEqual(JSON.parse(sent[1][3]), { text: "new" });

assert.equal(await client.forgetNote("x"), undefined);
assert.deepEqual(sent[2].slice(0, 2), ["DELETE", "https://service.test/notes/x"]);
assert.equal(sent[2][2]["x-token"], undefined);

await client.draw("c", { kind: "circle", radius: 2.5 });
assert.deepEqual(sent[3].slice(0, 2), ["PUT", "https://service.test/shapes/c:draw"]);
assert.deepEqual(JSON.parse(sent[3][3]), { kind: "circle", radius: 2.5 });

await assert.rejects(client.draw("c", { kind: "circle", radius: Number.NaN }), TypeError);
assert.equal(sent.length, 4);

assert.deepEqual(await client.showShape("s"), { kind: "square", side: 3 });

await assert.rejects(client.showNote("x"), (error) => error instanceof ClientError && error.status === 404);

// An answer that is no JSON of its type is refused as the other clients refuse it,
// an integer too large for a number to hold exactly among them.
const unfit202 = (error) => error instanceof ClientError && error.status === 202 && error.message === "the answer is not of its type";
const unfit = (error) => error instanceof ClientError && error.status === 200 && error.message === "the answer is not of its type";
for (let at = 0; at < 6; at += 1) {
  await assert.rejects(client.showNote("x"), unfit);
}
for (let at = 0; at < 2; at += 1) {
  await assert.rejects(client.showShape("s"), unfit);
}

assert.deepEqual(await client.showNote("x"), { text: "hi", meta: { n: -Number.MAX_SAFE_INTEGER } });

assert.deepEqual(await client.archiveNote("a"), { status: 200, body: { text: "kept" } });
assert.deepEqual(sent.at(-1).slice(0, 2), ["POST", "https://service.test/notes/a/archive"]);
assert.deepEqual(await client.archiveNote("a"), { status: 202, body: { id: "o 2" } });
assert.deepEqual(await client.archiveNote("a"), { status: 204 });
await assert.rejects(client.archiveNote("a"), (error) => error instanceof ClientError && error.status === 206);
await assert.rejects(client.archiveNote("a"), unfit202);

assert.deepEqual(await client.findNotes(["a b", "c"]), { text: "found" });
assert.equal(sent.at(-1)[1], "https://service.test/notes?tag=a%20b&tag=c");
await client.findNotes([], ["d"]);
assert.equal(sent.at(-1)[1], "https://service.test/notes?not=d");
assert.equal(sent.at(-1)[2]["x-token"], "s3cret");

answers.push(
  [409, '{"title": "Taken", "code": "NOTE_TAKEN"}'],
  [409, '{"code": "NOTE_SHIPPED"}'],
  [410, '{"code": "NOTE_GONE"}'],
  [206, '{"code": "NOTE_SHIPPED"}'],
  [500, "not a problem"],
);
for (const [call, refusal, status] of [
  [() => client.writeNote("no", { text: "new" }), "NOTE_TAKEN", 409],
  [() => client.writeNote("no", { text: "new" }), undefined, 409],
  [() => client.archiveNote("a"), "NOTE_GONE", 410],
  [() => client.archiveNote("a"), undefined, 206],
  [() => client.archiveNote("a"), undefined, 500],
]) {
  await assert.rejects(call(), (error) => {
    assert.ok(error instanceof ClientError);
    assert.deepEqual([error.refusal, error.status], [refusal, status]);
    return true;
  });
}

answers.push([204, ""]);
await new Client("https://service.test/", fetch).archiveNote("a");
assert.deepEqual(sent.at(-1)[2], { accept: "application/json" });

// The places a `422` names are read from its problem, and none from a body
// that names them otherwise or not at all.
const places = '{"status":422,"errors":[{"pointer":"/text","reason":"minLength","more":1}],"errors_cut":true}';
assert.deepEqual(new ClientError(422, places).invalid(), { errors: [{ pointer: "/text", reason: "minLength" }], cut: true });
assert.deepEqual(new ClientError(422, '{"errors":[],"errors_cut":false}').invalid(), { errors: [], cut: false });
for (const body of ['{"title":"Not Found"}', '', '[]', 'null', '{"errors":[],"errors_cut":0}', '{"errors":[{"pointer":1,"reason":"type"}],"errors_cut":false}', '{"errors":[{"pointer":"/a"}],"errors_cut":false}', '{"errors":[null],"errors_cut":false}', '{"errors":{},"errors_cut":false}', '{"errors_cut":false}']) {
  assert.equal(new ClientError(422, body).invalid(), undefined, body);
}

answers.push([200, 'data: {"text": "a"}\n\n'], [410, '{"code": "NOTE_GONE"}'], [404, ""]);
const events = await client.followNote("n 1");
assert.equal(events.opened.status, 200);
assert.ok(events.opened.headers instanceof Headers);
assert.equal(await new Response(events.opened.body).text(), 'data: {"text": "a"}\n\n');
assert.deepEqual(sent.at(-1).slice(0, 3), [
  "GET",
  "https://service.test/notes/n%201/events",
  { accept: "text/event-stream", "x-token": "s3cret" },
]);
assert.deepEqual(events.read('{"text": "a"}'), { text: "a" });
assert.throws(
  () => events.read('{"text": 3}'),
  (error) => error instanceof ClientError && error.message === "the event is not of its type",
);
for (const [status, refusal] of [[410, "NOTE_GONE"], [404, undefined]]) {
  await assert.rejects(client.followNote("n"), (error) => {
    assert.ok(error instanceof ClientError);
    assert.deepEqual([error.status, error.refusal], [status, refusal]);
    return true;
  });
}

answers.push(
  [
    200,
    "a note",
    {
      "content-type": "text/plain",
      "content-disposition": "attachment; filename=\"plain.txt\"; filename*=UTF-8''n%C3%B6te.txt",
    },
  ],
  [200, "a stream", { "content-type": "text/plain", "content-length": "8", "content-disposition": 'attachment; filename="plain.txt"' }],
  [404, ""],
);
const download = await client.exportNote("n");
assert.deepEqual(
  [download.name, download.contentType, new TextDecoder().decode(download.bytes)],
  ["n\u00f6te.txt", "text/plain", "a note"],
);
assert.equal(sent.at(-1)[2].accept, "*/*");
const opened = await client.downloadNote("n");
assert.deepEqual(
  [opened.fileName, opened.contentType, await new Response(opened.body).text()],
  ["plain.txt", "text/plain", "a stream"],
);
// Neither the body of an answer nor the value of a header is printed.
for (const [shown, secret] of [
  [download, "97"],
  [opened, "attachment"],
  [new ClientError(500, "s3cret"), "s3cret"],
]) {
  const printed = `${inspect(shown, { depth: 9 })} ${JSON.stringify(shown)}`;
  assert.ok(!printed.includes(secret), printed);
}
assert.equal(new ClientError(500, "s3cret").body, "s3cret");
// Each says how long what it hides is, where that is known.
assert.deepEqual([new ClientError(500, "s3cret").bodyLength, download.length, opened.length], [6, 6, 8]);
assert.ok(inspect(download).includes("length: 6"), inspect(download));
await assert.rejects(client.exportNote("n"), (error) => error instanceof ClientError && error.status === 404);

// The name of a file is the one `filename*` gives in UTF-8, and the one
// `filename` gives where that is in another charset or is not escaped as one.
for (const [disposition, name] of [
  ["attachment; filename*=latin-1''x.txt; filename=bare.txt", "bare.txt"],
  ["attachment; filename*=UTF-8''%FF.txt", undefined],
  ["attachment; filename*=UTF-8''%F", undefined],
  ["attachment; filename*=UTF-8''100%; filename=kept.txt", "kept.txt"],
  ["attachment; filename*=UTF-8''%+5.txt; filename=kept.txt", "kept.txt"],
  [undefined, undefined],
]) {
  answers.push([200, "a note", disposition === undefined ? {} : { "content-disposition": disposition }]);
  assert.equal((await client.exportNote("n")).name, name, String(disposition));
}

answers.push(
  [200, '[{"text": "a"}, {"text": "b"}]'],
  [200, "[]"],
  [200, '{"text": "a"}'],
  [200, '[{"text": "a"}, {"text": 3}]'],
  [200, '[{"text": "kept"}]'],
  [202, ""],
);
assert.deepEqual(await client.listNotes(), [{ text: "a" }, { text: "b" }]);
assert.deepEqual(sent.at(-1).slice(0, 3), [
  "GET",
  "https://service.test/notebook",
  { accept: "application/json", "x-token": "s3cret" },
]);
assert.deepEqual(await client.listNotes(), []);
// One note, and a list that holds what is no note, are no list of notes.
for (let at = 0; at < 2; at += 1) {
  await assert.rejects(client.listNotes(), unfit);
}
assert.deepEqual(await client.replaceNotes([{ text: "x" }, { text: "y" }]), { status: 200, body: [{ text: "kept" }] });
assert.deepEqual(sent.at(-1).slice(0, 2), ["PUT", "https://service.test/notebook"]);
assert.deepEqual(JSON.parse(sent.at(-1)[3]), [{ text: "x" }, { text: "y" }]);
assert.deepEqual(await client.replaceNotes([]), { status: 202 });
assert.equal(sent.at(-1)[3], "[]");

answers.push([200, "PNG", { "content-type": "image/png" }]);
const picture = await client.showPicture("n 1");
assert.deepEqual(
  [picture.name, picture.contentType, new TextDecoder().decode(picture.bytes)],
  [undefined, "image/png", "PNG"],
);
assert.deepEqual(sent.at(-1).slice(0, 3), [
  "GET",
  "https://service.test/notes/n%201/picture",
  { accept: "image/png", "x-token": "s3cret" },
]);

answers.push([503, ""], [204, ""], [201, '{"text": "copy"}'], [201, '{"text": "copy"}']);
const key = IdempotencyKey.random();
assert.match(key.value, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/u);
assert.notEqual(key.value, IdempotencyKey.random().value);
await assert.rejects(client.shipNote("a", key), (error) => error instanceof ClientError && error.status === 503);
await client.shipNote("a", key);
await client.copyNote("a", "b", key);
await client.copyNote("a");
const keyed = sent.slice(-4);
assert.deepEqual(
  keyed.map(([, , headers]) => headers["idempotency-key"]),
  [key.value, key.value, key.value, undefined],
);
assert.equal(keyed[2][1], "https://service.test/notes/a/copy?to=b");
assert.ok(keyed.every(([, , headers]) => headers["x-token"] === "s3cret"));
for (const text of ["a", "a b", "~!", 'a"', "k".repeat(255)]) {
  assert.equal(new IdempotencyKey(text).value, text);
}
for (const text of ["", " a", "a ", '"a', "a\nb", "a\n", "caf\u00e9", "k".repeat(256)]) {
  assert.throws(() => new IdempotencyKey(text), RangeError);
}

// A note archived before is answered with the note that is there,
// and a problem of the same status is an error.
const problem = { "content-type": " Application/Problem+JSON; charset=utf-8" };
answers.push(
  [200, '{"text": "mine"}'],
  [409, '{"text": "theirs"}'],
  [409, '{"code": "NOTE_SHIPPED", "text": "none"}', problem],
  [409, '{"text": "none"}', problem],
  [410, '{"text": "none"}'],
);
assert.deepEqual(await client.archiveNote("a"), { status: 200, body: { text: "mine" } });
assert.deepEqual(await client.archiveNote("a"), { status: 409, body: { text: "theirs" } });
for (const [status, refusal] of [
  [409, "NOTE_SHIPPED"],
  [409, undefined],
  [410, undefined],
]) {
  await assert.rejects(
    client.archiveNote("a"),
    (error) => error instanceof ClientError && error.status === status && error.refusal === refusal,
  );
}

console.log("it conforms");
