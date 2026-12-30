// node.js, serving an application that stands in for the module: what reaches it of
// each request, and what is answered in its place where a request is none of Fetch.
// It needs Node alone. Prints that it conforms, or each answer that was not the one
// it is to be.
import { connect } from "node:net";

import { said } from "../../lunarlight-moth/tests/hosts.mjs";
import { listen } from "../node.js";

// The application: it answers each request with its URL, and keeps each.
const asked = [];
const served = {
  limits: async () => ({ body: 16, connections: 8, read: 5_000, held: 10_000 }),
  fetch: async (request) => {
    asked.push(request);
    return new Response(request.url);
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
} finally {
  server.close();
  server.closeAllConnections();
}
said(failures);
