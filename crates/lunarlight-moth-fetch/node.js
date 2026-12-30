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

// A `Host` that names a host alone, and a port where it names one: a name, an
// IPv4 address or a bracketed IPv6 one, and no login, path or anything else.
const HOST = /^(?:\[[0-9A-Fa-f:.]+\]|[A-Za-z0-9.-]+)(?::[0-9]{1,5})?$/;

// The URL a request for `target` was sent to, or none where it names none.
//
// A target of the origin form, one that starts with `/`, is a path of the
// authority `host` names, or `localhost` where the request names none: it is
// joined to that, so that `//elsewhere/x` is a path and never another
// authority. A target of the absolute form is its own URL, where it is one of
// HTTP's with no login. Each other is none.
const where = (target, host) => {
  if (target.startsWith("/")) {
    const authority = host ?? "localhost";
    if (!HOST.test(authority)) return undefined;
    // The authority holds none of what ends one, so the target begins the path.
    return URL.parse(`http://${authority}${target}`) ?? undefined;
  }
  const url = URL.parse(target);
  const http = url?.protocol === "http:" || url?.protocol === "https:";
  return http && url.username === "" && url.password === "" ? url : undefined;
};

// The `Request` of Fetch `incoming` is. Its body is read as the application reads
// it, and what it does not read is let go of, which stops the client's.
const requested = (incoming) => {
  const headers = new Headers();
  for (let at = 0; at + 1 < incoming.rawHeaders.length; at += 2) {
    headers.append(incoming.rawHeaders[at], incoming.rawHeaders[at + 1]);
  }
  const url = where(incoming.url ?? "/", incoming.headers.host);
  if (url === undefined) throw new TypeError("the request names no URL");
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
// forbids, `TRACE` or `CONNECT`, or of a target or a `Host` no URL is made of,
// as `where` says:
// `400`, and the connection closed, as what follows its head is not read.
const refused = (outgoing) => {
  outgoing.writeHead(400, { connection: "close", "content-length": "0" });
  outgoing.end();
};

// Whether the client of `outgoing`, on `socket`, went, or its connection was
// broken off. The connection is the request's: an answer queued behind
// another on it, as a client that sends several at once has them, has none of
// its own until those before it are written.
const gone = (outgoing, socket) => outgoing.destroyed || socket.destroyed;

// Writes `response` to `outgoing`, the answer to a request read on `socket`,
// each part once the client took the one before, until it ends, its client
// goes, or it breaks off, when the connection is broken off so that no client
// takes a part for the whole.
//
// Where the client goes, its body is cancelled, and so whatever writes it, a
// stream of events or a handler's pieces, is told so and ends: the answer and
// the connection are each listened to, as a queued answer hears nothing of a
// connection that closes.
const written = async (response, outgoing, socket) => {
  const body = response.body;
  if (gone(outgoing, socket)) {
    await body?.cancel().catch(() => {});
    return;
  }
  const headers = [];
  for (const [name, value] of response.headers) headers.push(name, value);
  outgoing.writeHead(response.status, headers);
  if (!body) {
    outgoing.end();
    return;
  }
  const reader = body.getReader();
  const cancel = () => reader.cancel().catch(() => {});
  // What a wait for the client to take a part is woken by, where it waits.
  let woken = () => {};
  const wake = () => woken();
  const closed = () => {
    cancel();
    wake();
  };
  outgoing.once("close", closed);
  socket.once("close", closed);
  outgoing.on("drain", wake);
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (gone(outgoing, socket)) return;
      if (!outgoing.write(value) && !gone(outgoing, socket)) {
        await new Promise((drained) => {
          woken = drained;
        });
        woken = () => {};
      }
      if (gone(outgoing, socket)) return;
    }
    outgoing.end();
  } catch {
    outgoing.destroy();
  } finally {
    outgoing.off("close", closed).off("drain", wake);
    socket.off("close", closed);
    await cancel();
  }
};

// Listens as `options` says, `{ port, hostname }`, and serves each request to
// `served`, within its limits; answers the server once it listens.
export const listen = async (served, options = {}) => {
  const limits = await served.limits();
  const server = createServer({ requestTimeout: limits.read, headersTimeout: limits.read }, async (incoming, outgoing) => {
    const { socket } = incoming;
    const client = socket.remoteAddress;
    let request;
    try {
      request = requested(incoming);
    } catch {
      refused(outgoing);
      return;
    }
    try {
      await written(await served.fetch(request, { client }), outgoing, socket);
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
