// node.js, serving an application that stands in for the module: what reaches it of
// each request, and what is answered in its place where a request is none of Fetch.
// It needs Node alone. Prints that it conforms, or each answer that was not the one
// it is to be.
import { connect } from "node:net";

import { said } from "../../lunarlight-moth/tests/hosts.mjs";
import { listen } from "../node.js";

const waited = (time) => new Promise((done) => setTimeout(done, time));

// What publishes the answer to `/late`, a part every 20 milliseconds, and whether it
// was told its client went.
const publisher = { parts: 0, gone: false };

// Which of the answers to `/streamed` were told their client went, by the `n` each
// was asked with.
const cancelled = new Set();

// A body that does not end by itself, a part every 20 milliseconds, which notes that it
// was cancelled as `n`.
const endless = (n) =>
  new ReadableStream({
    async pull(controller) {
      await waited(20);
      controller.enqueue(new TextEncoder().encode(`${n}\n`));
    },
    cancel() {
      cancelled.add(n);
    },
  });

// The application: it answers each request with its URL, and keeps each; and `/late`,
// once its client may have gone, with a stream that does not end by itself.
const asked = [];
const served = {
  limits: async () => ({ body: 16, connections: 8, read: 5_000, held: 10_000 }),
  fetch: async (request) => {
    asked.push(request);
    const url = new URL(request.url);
    if (url.pathname === "/streamed") return new Response(endless(url.searchParams.get("n")));
    if (url.pathname !== "/late") return new Response(request.url);
    await waited(300);
    const body = new ReadableStream({
      async pull(controller) {
        await waited(20);
        publisher.parts += 1;
        controller.enqueue(new TextEncoder().encode("part\n"));
      },
      cancel() {
        publisher.gone = true;
      },
    });
    return new Response(body);
  },
};

// The status and the body `written`, a request as it is sent, are answered with, on a
// connection of its own.
const sent = (port, written) =>
  new Promise((answered, failed) => {
    const socket = connect(port, "127.0.0.1");
    let read = "";
    socket.setEncoding("latin1");
    socket.on("data", (part) => {
      read += part;
    });
    socket.on("error", failed);
    socket.on("close", () => {
      const status = Number(read.split(" ")[1]);
      answered({ status, body: read.slice(read.indexOf("\r\n\r\n") + 4) });
    });
    socket.setTimeout(5_000, () => socket.destroy());
    socket.write(written);
  });

const failures = [];
const check = (what, held) => {
  if (!held) failures.push(what);
};
const server = await listen(served, { hostname: "127.0.0.1" });
const { port } = server.address();
try {
  // A method Fetch forbids is no Request of Fetch: it is refused, and the server goes on.
  const trace = await sent(port, "TRACE / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
  check(`a TRACE: ${trace.status}`, trace.status === 400 && asked.length === 0);
  const after = await sent(port, "GET /after HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
  check(`a request after a TRACE: ${after.status} ${after.body}`, after.status === 200 && after.body.includes("http://localhost/after"));

  // A target of the origin form is a path of the authority `Host` names, however it
  // begins, and never another authority.
  const twice = await sent(port, "GET //evil.example/x HTTP/1.1\r\nHost: localhost:8080\r\nConnection: close\r\n\r\n");
  const reached = asked.at(-1) && new URL(asked.at(-1).url);
  check(
    `a target that begins with //: ${twice.status} ${reached}`,
    twice.status === 200 && reached.host === "localhost:8080" && reached.pathname === "//evil.example/x",
  );
  // A `Host` that is more than a host and a port is refused.
  for (const host of ["user:secret@localhost", "localhost/x", "localhost:8080:1", "local host"]) {
    const before = asked.length;
    const login = await sent(port, `GET /x HTTP/1.1\r\nHost: ${host}\r\nConnection: close\r\n\r\n`);
    check(`a Host of ${host}: ${login.status}`, login.status === 400 && asked.length === before);
  }
  // A target of the absolute form is its own URL where it is one of HTTP's, and is
  // refused otherwise, as one with a login is.
  const absolute = await sent(port, "GET http://other.example/y HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
  check(`a target of the absolute form: ${absolute.status}`, absolute.status === 200 && asked.at(-1).url === "http://other.example/y");
  for (const target of ["ftp://other.example/y", "http://user:secret@other.example/y", "*"]) {
    const before = asked.length;
    const other = await sent(port, `GET ${target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n`);
    check(`a target ${target}: ${other.status}`, other.status === 400 && asked.length === before);
  }

  // A client that goes before its answer begins: what publishes the answer is told so,
  // and publishes no more.
  const late = connect(port, "127.0.0.1");
  late.on("error", () => {});
  late.write("GET /late HTTP/1.1\r\nHost: localhost\r\n\r\n");
  await waited(50);
  late.destroy();
  const began = Date.now();
  while (!publisher.gone && Date.now() - began < 3_000) await waited(50);
  // A part under way as it was told may still be made; none after it is.
  await waited(100);
  const parts = publisher.parts;
  await waited(200);
  check(
    `a client that went before its answer: gone ${publisher.gone}, ${publisher.parts} parts`,
    publisher.gone && publisher.parts === parts,
  );

  // Two requests sent at once, the second's answer queued behind the first's, which
  // does not end: a client that goes cancels both.
  //
  // Node 26 destroys each answer queued on a connection itself as the connection
  // closes (its server's `abortOutgoing`), so there this passes even with a host that
  // listens on the answer alone, and no third request or answer held open makes it
  // fail: each is queued, and destroyed, the same way. It holds the host to the
  // socket's own close, for an implementation of `node:http` that does not.
  const pipelined = connect(port, "127.0.0.1");
  pipelined.on("error", () => {});
  pipelined.write("GET /streamed?n=1 HTTP/1.1\r\nHost: localhost\r\n\r\nGET /streamed?n=2 HTTP/1.1\r\nHost: localhost\r\n\r\n");
  await waited(300);
  pipelined.destroy();
  const dropped = Date.now();
  while (cancelled.size < 2 && Date.now() - dropped < 3_000) await waited(50);
  check(`two answers sent at once, their client gone: ${[...cancelled]} cancelled`, cancelled.has("1") && cancelled.has("2"));
} finally {
  server.close();
  server.closeAllConnections();
}
said(failures);
