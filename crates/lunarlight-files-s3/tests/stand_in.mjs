// What the stand-in for S3 of tests/s3.mjs is held to itself: that it refuses what S3
// refuses, so that a script whose program passes over it sent what S3 takes. A script that
// uses it runs these first.
import { createHash, createHmac } from "node:crypto";
import { request as asked } from "node:http";

import { BUCKET, KEY, KEY_ID, REGION, s3 } from "./s3.mjs";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hmac = (key, text) => createHmac("sha256", key).update(text).digest();
const DAY = "20261214";

// A way to send a request to `host`: signed as AWS Signature Version 4 has it, each part
// of it as `signed` says where that is not what is sent.
const sending =
  (host) =>
  (method, path, { body = "", headers = {}, signed = {}, chunked = false } = {}) => {
    const date = `${DAY}T120000Z`;
    const scope = `${signed.day ?? DAY}/${signed.region ?? REGION}/s3/aws4_request`;
    const payload = sha256(signed.body ?? body);
    const sent = { "x-amz-content-sha256": payload, "x-amz-date": date, ...headers };
    const said = { ...(signed.hostless ? {} : { host: signed.host ?? host }), ...sent, ...signed.headers };
    const names = Object.keys(said).sort();
    const [at, query = ""] = (signed.path ?? path).split("?");
    const lines = names.map((name) => `${name}:${said[name]}\n`).join("");
    const canonical = [signed.method ?? method, at, query, lines, names.join(";"), payload].join("\n");
    const key = hmac(hmac(hmac(hmac(`AWS4${signed.key ?? KEY}`, DAY), REGION), "s3"), "aws4_request");
    const signature = hmac(key, ["AWS4-HMAC-SHA256", date, scope, sha256(canonical)].join("\n")).toString("hex");
    const credential = `Credential=${signed.id ?? KEY_ID}/${scope}, SignedHeaders=${names.join(";")}, Signature=${signature}`;
    const reads = ["GET", "HEAD"].includes(method);
    const length = chunked ? { "transfer-encoding": "chunked" } : reads ? {} : { "content-length": Buffer.byteLength(body) };
    const authorization = signed.not ? {} : { authorization: `AWS4-HMAC-SHA256 ${credential}` };
    return new Promise((answered, failed) => {
      const [address, port] = host.split(":");
      const options = { host: address, port, method, path, agent: false, headers: { host, ...sent, ...length, ...authorization } };
      const outgoing = asked(options, (incoming) => {
        let text = "";
        incoming.on("error", failed);
        incoming.on("data", (part) => (text += part));
        incoming.on("end", () => answered({ status: incoming.statusCode, headers: incoming.headers, text }));
      });
      outgoing.on("error", failed);
      outgoing.setTimeout(5000, () => outgoing.destroy(new Error(`${method} ${path} was not answered`)));
      outgoing.end(body);
    });
  };

// Each way the stand-in is not what its scripts take it for: none where it is.
export const checked = async () => {
  const failures = [];
  const bucket = await s3();
  const send = sending(bucket.url.slice("http://".length));
  // Notes where `answer` is not of `status`, with the error `code` where it is one.
  const is = (what, answer, status, code = "") => {
    const got = answer.text.match(/<Code>([^<]*)<\/Code>/)?.[1] ?? "";
    if (answer.status !== status || (code !== "" && got !== code)) {
      failures.push(`the stand-in for S3, ${what}: ${answer.status} ${got}, not ${status} ${code}`);
    }
  };
  const same = (what, got, wanted) => {
    if (got !== wanted) failures.push(`the stand-in for S3, ${what}: ${JSON.stringify(got)}, not ${JSON.stringify(wanted)}`);
  };
  try {
    const at = `/${BUCKET}/in/a%20b`;
    const first = await send("PUT", at, { body: "0123456789" });
    is("an object put", first, 200);

    // A request is what was signed, or it is refused.
    for (const [what, code, signed] of [
      ["no signature", "AccessDenied", { not: true }],
      ["a host that is not signed", "AccessDenied", { hostless: true }],
      ["another key's name", "InvalidAccessKeyId", { id: "other" }],
      ["another day", "InvalidAccessKeyId", { day: "20261213" }],
      ["another region", "InvalidAccessKeyId", { region: "us-east-1" }],
      ["another body", "XAmzContentSHA256Mismatch", { body: "other" }],
      ["another key", "SignatureDoesNotMatch", { key: "other" }],
      ["another host", "SignatureDoesNotMatch", { host: "other" }],
      ["another method", "SignatureDoesNotMatch", { method: "PUT" }],
      ["another path", "SignatureDoesNotMatch", { path: `/${BUCKET}/other` }],
      ["another query", "SignatureDoesNotMatch", { path: `${at}?uploads=` }],
      ["another header", "SignatureDoesNotMatch", { headers: { "x-amz-date": `${DAY}T120001Z` } }],
    ]) {
      is(`${what} signed`, await send("GET", at, { signed }), 403, code);
    }
    is("a body of no length", await send("PUT", at, { body: "a", chunked: true }), 411, "MissingContentLength");

    // An object is read whole, by its range, and by its version.
    const whole = await send("GET", at);
    is("a read", whole, 200);
    same("what it holds", whole.text, "0123456789");
    same("its tag", whole.headers.etag, first.headers.etag);
    const head = await send("HEAD", at);
    is("a look", head, 200);
    same("the length of a look", `${head.headers["content-length"]} ${head.text}`, "10 ");
    for (const [range, part, said] of [
      ["bytes=2-4", "234", "bytes 2-4/10"],
      ["bytes=8-99", "89", "bytes 8-9/10"],
      ["bytes=9-9", "9", "bytes 9-9/10"],
    ]) {
      const read = await send("GET", at, { headers: { range, "if-match": first.headers.etag } });
      is(range, read, 206);
      same(range, `${read.text} ${read.headers["content-range"]}`, `${part} ${said}`);
    }
    is("a range past the end", await send("GET", at, { headers: { range: "bytes=10-12" } }), 416, "InvalidRange");
    const second = await send("PUT", at, { body: "new" });
    if (second.headers.etag === first.headers.etag) failures.push("the stand-in for S3: two objects have one tag");
    const old = { "if-match": first.headers.etag };
    is("another version", await send("GET", at, { headers: old }), 412, "PreconditionFailed");
    is("a look at another version", await send("HEAD", at, { headers: old }), 412);

    // What is there is not put over where that is asked, nor what is not there read.
    const fresh = { headers: { "if-none-match": "*" }, body: "a" };
    is("a put over an object", await send("PUT", at, fresh), 412, "PreconditionFailed");
    same("what was not put over", (await send("GET", at)).text, "new");
    is("a put where nothing is", await send("PUT", `/${BUCKET}/fresh`, fresh), 200);
    is("a removal", await send("DELETE", at), 204);
    is("a read of nothing", await send("GET", at), 404, "NoSuchKey");
    is("another bucket", await send("GET", "/other/a"), 404, "NoSuchBucket");
    is("a listing", await send("GET", `/${BUCKET}/`), 501, "NotImplemented");
    is("what it does not know", await send("POST", at), 501, "NotImplemented");

    // An upload in parts is its parts, each by its tag and in the order of their numbers.
    const parted = `/${BUCKET}/parted`;
    const begun = await send("POST", `${parted}?uploads=`);
    is("an upload begun", begun, 200);
    const id = begun.text.match(/<UploadId>([^<]*)<\/UploadId>/)?.[1];
    const put = async (number, body) => (await send("PUT", `${parted}?partNumber=${number}&uploadId=${id}`, { body })).headers.etag;
    const [two, one] = [await put(2, "two"), await put(1, "one ")];
    const joined = (...parts) =>
      `<CompleteMultipartUpload>${parts.map(([at, tag]) => `<Part><PartNumber>${at}</PartNumber><ETag>${tag}</ETag></Part>`).join("")}</CompleteMultipartUpload>`;
    const join = (key, ...parts) => send("POST", `${key}?uploadId=${id}`, { body: joined(...parts) });
    is("an upload joined of no part", await join(parted), 400, "InvalidPart");
    is("an upload joined of some parts", await join(parted, [1, one]), 400, "InvalidPart");
    is("an upload joined of another part", await join(parted, [1, one], [2, one]), 400, "InvalidPart");
    is("an upload joined in another order", await join(parted, [2, two], [1, one]), 400, "InvalidPart");
    is("an upload of another object", await join(at, [1, one], [2, two]), 404, "NoSuchUpload");
    is("an object not joined yet", await send("GET", parted), 404, "NoSuchKey");
    is("an upload joined", await join(parted, [1, one], [2, two]), 200);
    same("an upload joined", (await send("GET", parted)).text, "one two");
    is("an upload joined twice", await join(parted, [1, one], [2, two]), 404, "NoSuchUpload");
    const again = (await send("POST", `${parted}?uploads=`)).text.match(/<UploadId>([^<]*)<\/UploadId>/)?.[1];
    is("an upload of no part, joined of none", await send("POST", `${parted}?uploadId=${again}`, { body: joined() }), 400, "InvalidPart");
    is("an upload let go of", await send("DELETE", `${parted}?uploadId=${again}`), 204);
    is("an upload let go of twice", await send("DELETE", `${parted}?uploadId=${again}`), 404, "NoSuchUpload");
    same("what an upload let go of leaves", (await send("GET", parted)).text, "one two");
  } finally {
    bucket.end();
  }
  return failures;
};
