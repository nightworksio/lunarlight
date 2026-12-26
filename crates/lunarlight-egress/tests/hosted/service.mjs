// The service `lunarlight_testkit::hosted::egress_conformance` is sent to: one
// path for each way a service can answer.
import { createServer } from "node:http";

// How often an answer without end was given up by whoever read it.
let left = 0;

// How often a dripping answer, which never ends, was closed by whoever read it.
let dropped = 0;

const paths = {
  async echo(request, response) {
    let body = "";
    for await (const part of request) body += part;
    const { authorization, "content-length": length = "0" } = request.headers;
    // A value past ASCII goes out as its Latin-1 byte, as Node writes every header.
    response.writeHead(201, { "X-Test": "yes", "X-Note": "caf\u00e9" });
    response.end(`${request.method} ${request.url} ${authorization} ${length} ${body}`);
  },
  moved: (_, response) => response.writeHead(302, { Location: "/echo" }).end("over there"),
  said: (_, response) => response.writeHead(200, { "Content-Length": 12 }).end("abcdefghijkl"),
  unsaid(_, response) {
    response.write("abcdef");
    setTimeout(() => response.end("ghijkl"), 50);
  },
  empty: (_, response) => response.writeHead(204).end(),
  // A megabyte announced, six bytes sent, and the connection dropped.
  cut(request, response) {
    response.writeHead(200, { "Content-Length": 1_048_576 });
    response.write("abcdef", () => request.socket.destroy());
  },
  endless(_, response) {
    response.on("close", () => left++);
    const more = () => {
      while (!response.destroyed && response.write("a".repeat(65_536)));
    };
    response.on("drain", more);
    more();
  },
  // Without end as well, but a kibibyte a millisecond at most: a megabyte a second, so that no
  // reader, however fast, comes near the most a policy lets it read (128 MiB) within the time the
  // suite gives it, even where a busy host fires the reader's own timer seconds late.
  torrent(_, response) {
    const chunk = "a".repeat(1024);
    const flow = setInterval(() => response.writableNeedDrain || response.write(chunk), 1);
    response.on("close", () => clearInterval(flow));
  },
  left: (_, response) => response.end(String(left)),
  silent: () => {},
  dripping(_, response) {
    const drip = setInterval(() => response.write("a"), 20);
    response.on("close", () => {
      clearInterval(drip);
      dropped++;
    });
  },
  dropped: (_, response) => response.end(String(dropped)),
  stalled: (_, response) => response.write("a"),
  // Forty bytes a fortieth of a second apart, and then its end: longer in all than a reader that
  // waits a little between two parts waits, and never near that long between two.
  trickling(_, response) {
    let sent = 0;
    const drip = setInterval(() => {
      response.write("a");
      sent += 1;
      if (sent === 40) {
        clearInterval(drip);
        response.end();
      }
    }, 25);
    response.on("close", () => clearInterval(drip));
  },
  // A body taken half a mebibyte at a time, a twentieth of a second apart: longer in all than a
  // writer that waits a little for room waits, where the body is larger than what the connection
  // holds, and never near that long between two. The answer comes as it is taken, a byte for each
  // half mebibyte, so that a reader waits no longer between two parts either, and ends with the
  // length taken.
  sipping(request, response) {
    let length = 0;
    let taken = 0;
    response.writeHead(200);
    request.on("data", (part) => {
      length += part.length;
      taken += part.length;
      if (taken < 524_288) return;
      for (; taken >= 524_288; taken -= 524_288) response.write("a");
      request.pause();
      setTimeout(() => request.resume(), 50);
    });
    request.on("end", () => response.end(` ${length}`));
  },
  broken: (request) => request.socket.destroy(),
};

/** The URL of a service on this machine, and how it is ended. */
export async function served() {
  const server = createServer((request, response) => paths[request.url.split(/[/?]/)[1]](request, response));
  await new Promise((listening) => server.listen(0, "127.0.0.1", listening));
  const end = () => {
    server.closeAllConnections();
    server.close();
  };
  return { url: `http://127.0.0.1:${server.address().port}`, end };
}
