// A stand-in for S3 on this machine's loopback: one bucket, kept in memory, for the
// scripts that serve a program which keeps its files in S3 on a runtime of its own.
//
// It answers what `lunarlight-files-s3` asks of an object, as S3 answers it: a read of
// one, whole or a range of it, held to an `If-Match`; a look at one; a put, and one
// refused where an object is there; an upload in parts; and a removal. Anything else is
// `501`, so that a request it does not know fails the script that sent it.
//
// Each request is held to its signature (AWS Signature Version 4), worked out again
// from what arrived: a runtime that sends another path, another `Host` or another
// header than was signed is refused, as S3 refuses it, `403`. A body with no
// `Content-Length` is `411`, as S3 takes none.
import { createHash, createHmac, randomUUID } from "node:crypto";
import { createServer } from "node:http";

// What signs its requests, which opens nothing but this.
export const KEY_ID = "conformance";
export const KEY = "conformance";
export const BUCKET = "notes";
export const REGION = "eu-west-1";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hmac = (key, text) => createHmac("sha256", key).update(text).digest();

// Why `request` with `body` is not one the key signed, or nothing where it is.
const unsigned = (request, body) => {
  const { authorization = "", "x-amz-date": date = "", "x-amz-content-sha256": payload = "" } = request.headers;
  const said = authorization.match(/^AWS4-HMAC-SHA256 Credential=([^,]+), ?SignedHeaders=([^,]+), ?Signature=([0-9a-f]{64})$/);
  if (!said) return "AccessDenied";
  const [, credential, names, signature] = said;
  const scope = `${date.slice(0, 8)}/${REGION}/s3/aws4_request`;
  if (credential !== `${KEY_ID}/${scope}`) return "InvalidAccessKeyId";
  if (payload !== sha256(body)) return "XAmzContentSHA256Mismatch";
  const signed = names.split(";");
  if (!signed.includes("host")) return "AccessDenied";
  const [path, query = ""] = request.url.split("?");
  const headers = signed.map((name) => `${name}:${(request.headers[name] ?? "").trim().replace(/ +/g, " ")}\n`);
  const canonical = [request.method, path, query.split("&").sort().join("&"), headers.join(""), names, payload].join("\n");
  const day = hmac(`AWS4${KEY}`, date.slice(0, 8));
  const key = hmac(hmac(hmac(day, REGION), "s3"), "aws4_request");
  const wanted = hmac(key, ["AWS4-HMAC-SHA256", date, scope, sha256(canonical)].join("\n")).toString("hex");
  return signature === wanted ? undefined : "SignatureDoesNotMatch";
};

// The range `asked` names of `length` bytes, as its first and its last, where it is one.
const ranged = (asked, length) => {
  const [, first, last] = asked?.match(/^bytes=([0-9]+)-([0-9]+)$/) ?? [];
  return first === undefined ? undefined : [Number(first), Math.min(Number(last), length - 1)];
};

// S3 on a free port of the loopback: where it is, and how it is ended.
export const s3 = async () => {
  const objects = new Map();
  const uploads = new Map();
  const put = (key, bytes) => {
    const tag = `"${randomUUID()}"`;
    objects.set(key, { bytes, tag, at: new Date().toUTCString() });
    return tag;
  };

  const answer = (request, body) => {
    const failed = (status, code) => ({ status, body: `<Error><Code>${code}</Code><Message>${code}</Message></Error>` });
    const refused = unsigned(request, body);
    if (refused) return failed(403, refused);
    if (body.length > 0 && request.headers["content-length"] === undefined) return failed(411, "MissingContentLength");
    const url = new URL(request.url, "http://s3");
    const [, bucket, ...rest] = url.pathname.split("/");
    if (bucket !== BUCKET) return failed(404, "NoSuchBucket");
    const key = decodeURIComponent(rest.join("/"));
    if (key === "") return failed(501, "NotImplemented");
    const upload = url.searchParams.get("uploadId");
    const asked = `${request.method}${url.searchParams.has("uploads") ? " uploads" : ""}${upload === null ? "" : " upload"}`;
    if (upload !== null && uploads.get(upload)?.key !== key) return failed(404, "NoSuchUpload");
    const held = objects.get(key);
    switch (asked) {
      case "HEAD":
      case "GET": {
        if (!held) return failed(404, "NoSuchKey");
        const wanted = request.headers["if-match"];
        if (wanted !== undefined && wanted !== held.tag) return failed(412, "PreconditionFailed");
        const headers = { ETag: held.tag, "Last-Modified": held.at, "Accept-Ranges": "bytes" };
        const range = request.method === "GET" ? ranged(request.headers.range, held.bytes.length) : undefined;
        if (!range) return { status: 200, headers, body: held.bytes };
        const [first, last] = range;
        if (first > last) return failed(416, "InvalidRange");
        headers["Content-Range"] = `bytes ${first}-${last}/${held.bytes.length}`;
        return { status: 206, headers, body: held.bytes.subarray(first, last + 1) };
      }
      case "PUT":
        if (held && request.headers["if-none-match"] === "*") return failed(412, "PreconditionFailed");
        return { status: 200, headers: { ETag: put(key, body) } };
      case "DELETE":
        objects.delete(key);
        return { status: 204 };
      case "POST uploads": {
        const id = randomUUID();
        uploads.set(id, { key, parts: new Map() });
        const said = `<UploadId>${id}</UploadId>`;
        return { status: 200, body: `<InitiateMultipartUploadResult>${said}</InitiateMultipartUploadResult>` };
      }
      case "PUT upload": {
        const tag = `"${randomUUID()}"`;
        uploads.get(upload).parts.set(Number(url.searchParams.get("partNumber")), { bytes: body, tag });
        return { status: 200, headers: { ETag: tag } };
      }
      case "POST upload": {
        const parts = [...uploads.get(upload).parts.entries()].sort(([a], [b]) => a - b);
        const named = [...body.toString("utf8").matchAll(/<PartNumber>([0-9]+)<\/PartNumber><ETag>([^<]*)<\/ETag>/g)];
        const same = named.length === parts.length && named.every(([, at, tag], place) => Number(at) === parts[place][0] && tag === parts[place][1].tag);
        if (!same || parts.length === 0) return failed(400, "InvalidPart");
        uploads.delete(upload);
        put(key, Buffer.concat(parts.map(([, { bytes }]) => bytes)));
        return { status: 200, body: "<CompleteMultipartUploadResult><Key></Key></CompleteMultipartUploadResult>" };
      }
      case "DELETE upload":
        uploads.delete(upload);
        return { status: 204 };
      default:
        return failed(501, "NotImplemented");
    }
  };

  const server = createServer((request, response) => {
    const parts = [];
    request.on("data", (part) => parts.push(part));
    request.on("end", () => {
      const { status, headers = {}, body = "" } = answer(request, Buffer.concat(parts));
      const length = status === 204 ? {} : { "Content-Length": Buffer.byteLength(body) };
      response.writeHead(status, { ...headers, ...length });
      response.end(request.method === "HEAD" ? undefined : body);
    });
  });
  await new Promise((listens) => server.listen(0, "127.0.0.1", listens));
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    end: () => {
      server.closeAllConnections();
      server.close();
    },
  };
};
