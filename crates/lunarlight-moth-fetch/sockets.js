// The sockets of Node, Bun and Deno, in the shapes lunarlight-moth-fetch takes them in
// as ports: `connect`, as the one of `cloudflare:sockets` is, over their `node:net` and
// `node:tls`; and `outward(app)`, a `connect` and, for Node and Deno, a `fetch` that
// reach addresses out on the internet alone.
//
//     const { fetch: checked } = outward(app);
//     // `fetch` and `connect` for servers of your own, `checked` for what others name.
//     const ports = { fetch, connect, checked };
//
// What `outward` holds to, so that a name somebody else wrote leads nowhere within:
//
// - A host is looked up once, and refused where any address it stands for is not out on
//   the internet, by the glue's `mothPublic`, the rules of `lunarlight-egress`.
// - The connection is made to an address of that one answer. No name is handed on, so
//   none is looked up again and a name that stands for another address a moment later
//   leads nowhere new; and the address that was connected to is judged once more before
//   anything is written to it.
// - `fetch` does all of this again at each redirect. It sends over the connection that
//   was judged, which `node:http` has to take as it is handed one. Node's and Deno's do,
//   which the tests hold; of Bun's it is not known, so there it is refused, by name, and
//   sends nothing.
//
// TLS is agreed with a certificate that is trusted and names the host, whatever
// `NODE_TLS_REJECT_UNAUTHORIZED` says.
import { lookup } from "node:dns/promises";
import { request as requestOver } from "node:http";
import { connect as connectTcp, isIP } from "node:net";
import { pipeline, Readable } from "node:stream";
import { connect as connectTls } from "node:tls";
import { createBrotliDecompress, createGunzip, createInflate } from "node:zlib";

// What is said where a host leads within, which names no address: whoever wrote the
// host may read it, and would learn the network's layout from it.
const INWARD = "the host stands for an address that is not out on the internet";

const nothing = () => {};

// A socket of TCP to `hostname` and `port`, connected, each address of which `reaches`
// allows, and destroyed as `signal` is aborted.
const connected = async ({ hostname, port }, { reaches, signal, allowHalfOpen }) => {
  const family = isIP(hostname);
  const found = family === 0 ? await lookup(hostname, { all: true }) : [{ address: hostname, family }];
  if (found.length === 0) throw new Error("the host stands for no address");
  if (!found.every(({ address }) => reaches(address))) throw new Error(INWARD);
  const socket = connectTcp({
    host: hostname,
    port,
    allowHalfOpen,
    signal,
    autoSelectFamily: true,
    // The answer that was judged, in place of a lookup of the socket's own.
    lookup: (_host, options, done) => {
      if (options.all) done(null, found);
      else done(null, found[0].address, found[0].family);
    },
  });
  await new Promise((done, failed) => {
    socket.once("connect", done).once("error", failed);
  });
  socket.on("error", nothing);
  if (!reaches(socket.remoteAddress)) {
    socket.destroy();
    throw new Error(INWARD);
  }
  return socket;
};

// `socket` turned to TLS with a server whose certificate is trusted and names
// `hostname`; destroyed where it is not, and as `signal` is aborted.
const secured = async (socket, hostname, signal) => {
  // The one dot a name may end in is its root's, and no certificate has it.
  const host = hostname.replace(/\.$/, "");
  const secure = connectTls({
    socket,
    host,
    // An address is no name to ask a server for, and is held to the certificate's
    // addresses by `host`.
    servername: isIP(host) === 0 ? host : "",
    rejectUnauthorized: true,
  });
  const stop = () => secure.destroy(signal.reason);
  signal.addEventListener("abort", stop, { once: true });
  try {
    await new Promise((done, failed) => {
      secure.once("secureConnect", done).once("error", failed);
      secure.once("close", () => failed(new Error("the connection closed before TLS was agreed")));
    });
  } catch (error) {
    secure.destroy();
    socket.destroy();
    throw error;
  } finally {
    signal.removeEventListener("abort", stop);
  }
  secure.on("error", nothing);
  return secure;
};

// The next bytes `socket` received, or nothing where the other side ended.
const received = (socket) =>
  new Promise((done, failed) => {
    const settled = (settle, value) => {
      socket.off("readable", look).off("end", ended).off("close", gone);
      settle(value);
    };
    const look = () => {
      const bytes = socket.read();
      if (bytes !== null) settled(done, bytes);
    };
    const ended = () => settled(done, undefined);
    const gone = () => settled(failed, socket.errored ?? new Error("the connection closed"));
    if (socket.readableEnded) return done(undefined);
    if (socket.destroyed) return failed(socket.errored ?? new Error("the connection closed"));
    socket.on("readable", look).on("end", ended).on("close", gone);
    look();
  });

// A connection in the shape of a `Socket` of `cloudflare:sockets`, over the socket
// `opening` answers, to `hostname`.
const connection = (hostname, opening, secureTransport) => {
  const aborter = new AbortController();
  let socket;
  // Whether TLS took the socket over, after which nothing goes over this one.
  let turned = false;
  let reading = false;
  const open = opening(aborter.signal).then((made) => {
    socket = made;
    return made;
  });
  const closed = open.then(
    (socket) =>
      new Promise((done, failed) => {
        const gone = () => (socket.errored ? failed(socket.errored) : done());
        if (socket.closed) gone();
        else socket.once("close", gone);
      }),
  );
  const opened = open.then(({ remoteAddress, localAddress }) => ({ remoteAddress, localAddress }));
  // Whoever asks for either is told; where nobody does, nothing is thrown.
  opened.catch(nothing);
  closed.catch(nothing);

  const readable = new ReadableStream(
    {
      async pull(controller) {
        reading = true;
        try {
          const bytes = await received(await open);
          if (bytes === undefined) controller.close();
          else controller.enqueue(new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
        } finally {
          reading = false;
        }
      },
      cancel: () => close(),
    },
    // Nothing is read before it is asked for, so that what was received and not asked
    // for is still the socket's as TLS begins.
    { highWaterMark: 0 },
  );
  const writable = new WritableStream({
    async write(chunk) {
      const socket = await open;
      if (turned) throw new Error("TLS took the connection over");
      await new Promise((done, failed) => {
        socket.write(chunk, (error) => (error ? failed(error) : done()));
      });
    },
    close: async () => {
      const socket = await open;
      if (!turned) socket.end();
    },
    abort: () => close(),
  });

  // Ends the connection once what was written is sent, or gives up opening it.
  const close = async () => {
    if (socket === undefined) aborter.abort();
    else if (!turned) socket.end(() => socket.destroy());
    await closed.catch(nothing);
  };

  // Why the connection does not turn to TLS as it stands, or nothing where it does.
  //
  // What the other side sent beyond what was read would be taken for what came over TLS
  // (RFC 3207, section 6), so a connection that holds any is given up on.
  const unturnable = () => {
    if (reading) return "a read was still waiting as TLS began";
    if (socket?.readableLength > 0) return "more was received than was read before TLS began";
    if (socket?.destroyed || socket?.readableEnded) return "the connection closed before TLS began";
    return undefined;
  };

  // The same connection turned to TLS in place, with a server whose certificate names
  // `expectedServerHostname`. It is the only way on: this one carries nothing more, and
  // where TLS is not agreed the connection is ended, so nothing goes on in the clear.
  const startTls = ({ expectedServerHostname = hostname } = {}) => {
    if (secureTransport !== "starttls") throw new TypeError("the connection was not opened to turn to TLS");
    if (turned) throw new TypeError("the connection turned to TLS already");
    turned = true;
    const refused = (why) => {
      socket?.destroy();
      aborter.abort();
      return new Error(why);
    };
    const why = unturnable();
    if (why !== undefined) throw refused(why);
    const turning = async (signal) => {
      const plain = await open;
      signal.throwIfAborted();
      const why = unturnable();
      if (why !== undefined) throw refused(why);
      return secured(plain, expectedServerHostname, signal);
    };
    return connection(
      expectedServerHostname,
      (signal) =>
        turning(signal).catch((error) => {
          refused();
          throw error;
        }),
      "on",
    );
  };

  return { readable, writable, opened, closed, close, startTls, secureTransport, upgraded: false };
};

// A host and a port, written as one text, an IPv6 address in brackets.
const PLACE = /^(?:\[([^[\]]+)\]|([^:[\]]+)):(\d{1,5})$/;

// Where `address` leads: a text, or `{ hostname, port }`.
const placed = (address) => {
  const [, six, host, port] =
    typeof address === "string" ? (PLACE.exec(address) ?? []) : [, undefined, address?.hostname, address?.port];
  const hostname = six ?? host?.replace(/^\[(.*)\]$/, "$1");
  const number = Number(port);
  if (!hostname || !Number.isInteger(number) || number < 1 || number > 65_535) {
    throw new TypeError("a connection is to a host and a port");
  }
  return { hostname, port: number };
};

// How a connection may be secured: not at all, from its first byte, or in place.
const TRANSPORTS = new Set(["off", "on", "starttls"]);

// A `connect` that reaches the addresses `reaches` allows.
const opener =
  (reaches) =>
  (address, { secureTransport = "off", allowHalfOpen = false } = {}) => {
    const place = placed(address);
    if (!TRANSPORTS.has(secureTransport)) throw new TypeError("a connection is off, on or starttls");
    const opening = async (signal) => {
      const socket = await connected(place, { reaches, signal, allowHalfOpen });
      return secureTransport === "on" ? secured(socket, place.hostname, signal) : socket;
    };
    return connection(place.hostname, opening, secureTransport);
  };

// The statuses `fetch` follows, and how many redirects it does at most.
const REDIRECTS = new Set([301, 302, 303, 307, 308]);
const MOST_REDIRECTS = 20;

// The statuses whose answer has no body.
const BODILESS = new Set([204, 205, 304]);

// What is a connection's own, and never the caller's to say.
const OF_THE_CONNECTION = ["connection", "content-length", "expect", "host", "keep-alive", "te", "trailer", "transfer-encoding", "upgrade"];

// What is not sent on to another origin than it was written for.
const OF_THE_ORIGIN = ["authorization", "cookie", "proxy-authorization"];

// What undoes each coding a body comes in.
const DECODERS = { br: createBrotliDecompress, deflate: createInflate, gzip: createGunzip, "x-gzip": createGunzip };

// The body `incoming` is, with what it is coded in undone, as `fetch` hands it over. One
// coded in what nothing here undoes is handed over as it came.
const decoded = (incoming) => {
  const codings = (incoming.headers["content-encoding"] ?? "")
    .split(",")
    .map((coding) => coding.trim().toLowerCase())
    .filter((coding) => coding !== "" && coding !== "identity");
  const known = codings.every((coding) => Object.hasOwn(DECODERS, coding));
  const decoders = known ? codings.reverse().map((coding) => DECODERS[coding]()) : [];
  return decoders.length === 0 ? incoming : pipeline(incoming, ...decoders, nothing);
};

// One request sent, over a connection of its own, and its answer, whatever its status.
const sent = async ({ url, method, headers, body, signal }, reaches) => {
  const secure = url.protocol === "https:";
  const hostname = url.hostname.replace(/^\[(.*)\]$/, "$1");
  const port = Number(url.port) || (secure ? 443 : 80);
  const plain = await connected({ hostname, port }, { reaches, signal, allowHalfOpen: false });
  const socket = secure ? await secured(plain, hostname, signal) : plain;
  const written = new Headers(headers);
  for (const name of OF_THE_CONNECTION) written.delete(name);
  if (!written.has("accept")) written.set("accept", "*/*");
  if (!written.has("accept-encoding")) written.set("accept-encoding", "gzip, deflate, br");
  if (body || ["PATCH", "POST", "PUT"].includes(method)) written.set("content-length", String(body?.byteLength ?? 0));
  const incoming = await new Promise((done, failed) => {
    const outgoing = requestOver({
      createConnection: () => socket,
      method,
      path: `${url.pathname}${url.search}`,
      setHost: false,
      headers: { host: url.host, connection: "close", ...Object.fromEntries(written) },
    });
    outgoing.once("response", done).once("error", failed);
    outgoing.end(body);
  });
  const answered = new Headers();
  for (let at = 0; at + 1 < incoming.rawHeaders.length; at += 2) {
    answered.append(incoming.rawHeaders[at], incoming.rawHeaders[at + 1]);
  }
  return { status: incoming.statusCode, statusText: incoming.statusMessage, headers: answered, incoming };
};

// The `Response` of `answer`, to a request for `url`.
const responded = ({ status, statusText, headers, incoming }, url, method, redirected) => {
  const bodied = method !== "HEAD" && !BODILESS.has(status);
  // Its connection ends with it, whether or not the server ends it.
  if (!bodied) incoming.destroy();
  const response = new Response(bodied ? Readable.toWeb(decoded(incoming)) : null, { status, statusText, headers });
  return Object.defineProperties(response, { url: { value: url.href }, redirected: { value: redirected } });
};

// Why a `fetch` that reaches nowhere failed.
const failed = (why, cause) => new TypeError(`fetch failed: ${why}`, { cause });

// Refuses `url` where Fetch asks no server for it.
const fetchable = (url) => {
  if (!["http:", "https:"].includes(url.protocol)) throw failed("its URL is not one of HTTP");
  if (url.username || url.password) throw failed("its URL names a user");
};

// Turns what is `asked` into what is asked at `next`, to which an answer of `status` led:
// what is for the one origin is not told to another, and a form that was posted is not
// posted again, as Fetch has it.
const redirected = (asked, status, next) => {
  if (next.origin !== asked.url.origin) for (const name of OF_THE_ORIGIN) asked.headers.delete(name);
  const posted = asked.method === "POST" && [301, 302].includes(status);
  if (posted || (status === 303 && !["GET", "HEAD"].includes(asked.method))) {
    asked.method = "GET";
    asked.body = undefined;
    for (const name of ["content-encoding", "content-language", "content-location", "content-type"]) asked.headers.delete(name);
  }
  asked.url = next;
};

// A `fetch` that reaches the addresses `reaches` allows, at each redirect it follows.
//
// It is the one of Fetch as a server asks it: each request over a connection of its own,
// its body read whole before it is sent, with no cache, no cookies and no proxy.
const fetcher = (reaches) => async (input, init) => {
  if ("Bun" in globalThis) throw new Error("the `fetch` of `outward` is not for Bun, whose own would not be held to the addresses that were checked");
  const request = new Request(input, init);
  const { signal, redirect } = request;
  signal.throwIfAborted();
  const asked = {
    url: new URL(request.url),
    method: request.method,
    headers: new Headers(request.headers),
    body: request.body ? new Uint8Array(await request.arrayBuffer()) : undefined,
    signal,
  };
  for (let followed = 0; ; followed += 1) {
    asked.url.hash = "";
    fetchable(asked.url);
    let answer;
    try {
      answer = await sent(asked, reaches);
    } catch (error) {
      signal.throwIfAborted();
      throw failed(error.message, error);
    }
    const location = REDIRECTS.has(answer.status) ? answer.headers.get("location") : null;
    if (location === null || redirect === "manual") return responded(answer, asked.url, asked.method, followed > 0);
    answer.incoming.destroy();
    if (redirect === "error") throw failed("it was answered with a redirect");
    if (followed === MOST_REDIRECTS) throw failed("it was redirected too often");
    const next = URL.parse(location, asked.url.href);
    if (next === null) throw failed("it was redirected to no URL");
    redirected(asked, answer.status, next);
  }
};

// Opens a connection to any address, as `connect` of `cloudflare:sockets` does:
// `connect(address, { secureTransport, allowHalfOpen })`, for Node, Bun and Deno.
export const connect = opener(() => true);

// A `connect` for Node, Bun and Deno and a `fetch` for Node and Deno that reach addresses
// out on the internet alone, by the rules of the glue `app`. A connection whose address
// the runtime does not tell is to none of them.
export const outward = (app) => {
  const reaches = (address) => typeof address === "string" && app.mothPublic(address) === true;
  return { connect: opener(reaches), fetch: fetcher(reaches) };
};
