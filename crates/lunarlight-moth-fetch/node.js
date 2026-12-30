// The server that serves an application of lunarlight-moth-fetch in Node: each
// request `node:http` reads handed to `served`, what `host` of fetch.js
// answers, as a `Request` of Fetch, and its `Response` written back.
//
// It keeps to the limits the application is served within, as `limits()`
// reads them: as many connections at once, a request's head and its body each
// given `read` milliseconds to arrive, and a connection held `held` at most. A
// body is read as far as the application reads it, one byte past its limit at
// most, so it refuses one too long without the rest being read.
import { createServer } from "node:http";
import { Readable } from "node:stream";

// The URL a request for `target` was sent to: at the authority its `Host` names,
// or at `localhost` where it names none a URL holds, which the application then
// reads its `Host` for itself.
const where = (target, host) => {
  try {
    return new URL(target, `http://${host ?? "localhost"}`);
  } catch {
    return new URL(target, "http://localhost");
  }
};

// The `Request` of Fetch `incoming` is. Its body is read as the application reads
// it, and what it does not read is let go of, which stops the client's.
const requested = (incoming) => {
  const headers = new Headers();
  for (let at = 0; at + 1 < incoming.rawHeaders.length; at += 2) {
    headers.append(incoming.rawHeaders[at], incoming.rawHeaders[at + 1]);
  }
  const url = where(incoming.url ?? "/", incoming.headers.host);
  const method = incoming.method ?? "GET";
  const bodied = method !== "GET" && method !== "HEAD";
  return new Request(url, {
    method,
    headers,
    body: bodied ? Readable.toWeb(incoming) : undefined,
    duplex: bodied ? "half" : undefined,
  });
};

// Answers a request that is no `Request` of Fetch, as one of a method Fetch
// forbids, `TRACE` or `CONNECT`, or of a target or a `Host` no URL is made of:
// `400`, and the connection closed, as what follows its head is not read.
const refused = (outgoing) => {
  outgoing.writeHead(400, { connection: "close", "content-length": "0" });
  outgoing.end();
};

// Writes `response` to `outgoing`, each part once the client took the one
// before, until it ends, its client goes, or it breaks off, when the
// connection is broken off so that no client takes a part for the whole.
const written = async (response, outgoing) => {
  const headers = [];
  for (const [name, value] of response.headers) headers.push(name, value);
  outgoing.writeHead(response.status, headers);
  if (!response.body) {
    outgoing.end();
    return;
  }
  const reader = response.body.getReader();
  outgoing.on("close", () => reader.cancel().catch(() => {}));
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!outgoing.write(value)) {
        await new Promise((drained) => outgoing.once("drain", drained).once("close", drained));
      }
    }
    outgoing.end();
  } catch {
    outgoing.destroy();
  }
};

// Listens as `options` says, `{ port, hostname }`, and serves each request to
// `served`, within its limits; answers the server once it listens.
export const listen = async (served, options = {}) => {
  const limits = await served.limits();
  const server = createServer({ requestTimeout: limits.read, headersTimeout: limits.read }, async (incoming, outgoing) => {
    const client = incoming.socket.remoteAddress;
    let request;
    try {
      request = requested(incoming);
    } catch {
      refused(outgoing);
      return;
    }
    try {
      await written(await served.fetch(request, { client }), outgoing);
    } catch (error) {
      console.error("lunarlight-moth-fetch: a request was not answered", error);
      outgoing.destroy();
    }
  });
  server.maxConnections = limits.connections;
  server.keepAliveTimeout = Math.min(limits.held, 5_000);
  server.on("connection", (socket) => {
    const cut = setTimeout(() => socket.destroy(), limits.held);
    cut.unref();
    socket.once("close", () => clearTimeout(cut));
  });
  await new Promise((listening, failed) => {
    server.once("error", failed);
    server.listen(options.port ?? 0, options.hostname, () => {
      server.off("error", failed);
      listening();
    });
  });
  return server;
};
