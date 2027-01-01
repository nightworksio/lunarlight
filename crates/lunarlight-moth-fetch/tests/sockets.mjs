// sockets.js, in the runtime the first argument names, `node`, `deno` or `bun`, and Node
// where it names none: the servers it is asked over are this script's, in Node, and what is
// asked of it is tests/sockets-client.mjs', run in that runtime. A connection in the clear,
// over TLS and turned to TLS in place; what one that turns refuses, where the server speaks
// no TLS, sent more before it or shows a certificate of another name; and the `connect` and
// the `fetch` that reach allowed addresses alone, a name looked up once and each redirect
// judged anew. The glue's rules are stood in for, as node.mjs asks the real ones.
//
// It needs Node, that runtime, and `openssl`, which makes the certificate the servers show.
// Prints that it conforms, or each thing that was not as it is to be.
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer as createWeb } from "node:http";
import { createServer as createSecureWeb } from "node:https";
import { createServer as createTcp } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer as createSecure, TLSSocket } from "node:tls";
import { pathToFileURL } from "node:url";
import { brotliCompressSync, gzipSync } from "node:zlib";

// How each runtime runs a script: with every permission, and no lockfile or configuration
// of a directory above it.
const RUNTIMES = {
  node: [process.execPath],
  deno: ["deno", "run", "--quiet", "--no-config", "--no-lock", "--allow-all"],
  bun: ["bun", "run"],
};
const runtime = process.argv[2] ?? "node";
const [command, ...given] = RUNTIMES[runtime];

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
const text = (bytes) => new TextDecoder().decode(bytes);

// Each server by its name, and what it heard.
const servers = {};
const hearing = {};
const listening = async (name, server, heard = []) => {
  servers[name] = server;
  hearing[name] = heard;
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return server.address().port;
};

try {
  const named = (file, subject) =>
    execFileSync(
      "openssl",
      ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "2"].concat(
        ["-subj", `/CN=${file}`, "-addext", `subjectAltName=${subject}`],
        ["-keyout", join(out, `${file}.key`), "-out", join(out, `${file}.pem`)],
      ),
      { stdio: "ignore" },
    );
  named("mail", "DNS:mail.test,DNS:web.test,IP:127.0.0.1");
  named("stranger", "DNS:mail.test");
  const [key, cert] = [readFileSync(join(out, "mail.key")), readFileSync(join(out, "mail.pem"))];

  // A server of lines: it greets, answers each line it is sent, and turns to TLS once it
  // is asked to, as `how` says.
  const mail = (how) => {
    const shown = how === "stranger" ? { key: readFileSync(join(out, "stranger.key")), cert: readFileSync(join(out, "stranger.pem")) } : { key, cert };
    const heard = [];
    const server = createTcp((socket) => {
      socket.on("error", () => {});
      socket.write("220 ready\r\n");
      const line = (over) => (part) => {
        heard.push(text(part));
        if (text(part) !== "STARTTLS\r\n") {
          over.write(`250 ${text(part)}`);
          return;
        }
        socket.off("data", listen);
        if (how === "clear") {
          // It says it turns, and goes on in the clear.
          socket.write("220 go on\r\n");
          socket.on("data", (part) => heard.push(part.toString("latin1")));
          setTimeout(() => socket.write("250 in the clear\r\n"), 50);
          return;
        }
        if (how === "ends") {
          socket.end("220 go on\r\n");
          return;
        }
        socket.write("220 go on\r\n", () => {
          if (how === "ahead") setTimeout(() => socket.write("250 forged\r\n"), 20);
          const secure = new TLSSocket(socket, { isServer: true, ...shown });
          secure.on("error", () => {});
          secure.on("data", line(secure));
        });
      };
      const listen = line(socket);
      socket.on("data", listen);
    });
    return { server, heard };
  };

  // One that sends more as soon as it heard anything, before TLS is asked for.
  const ahead = [];
  const quick = createTcp((socket) => {
    socket.on("error", () => {});
    socket.write("220 go on\r\n");
    socket.on("data", (part) => ahead.push(part.toString("latin1")));
    socket.once("data", () => socket.write("250 forged\r\n"));
  });

  // A server of HTTP that answers what it was asked, and redirects, and one whose
  // connections it never ends.
  const requests = [];
  const answering = (incoming, outgoing) => {
    let body = "";
    incoming.on("data", (part) => {
      body += part;
    });
    incoming.on("end", () => {
      const { method, url, headers } = incoming;
      requests.push({ method, url, headers, body });
      const to = new URL(url, "http://localhost").searchParams;
      if (to.has("to")) outgoing.writeHead(Number(to.get("status") ?? 302), { location: to.get("to") }).end("moved");
      else if (url === "/gzip") outgoing.writeHead(200, { "content-encoding": "gzip" }).end(gzipSync("packed"));
      else if (url === "/twice") outgoing.writeHead(200, { "content-encoding": "gzip, br" }).end(brotliCompressSync(gzipSync("packed")));
      else if (url === "/odd") outgoing.writeHead(200, { "content-encoding": "odd" }).end("as it came");
      else if (url === "/partly") outgoing.writeHead(200, { "content-encoding": "gzip, odd" }).end("as it came");
      else if (url === "/none") outgoing.writeHead(204).end();
      else if (url === "/cookies") outgoing.writeHead(200, { "set-cookie": ["a=1", "b=2"] }).end();
      else if (url === "/slow") outgoing.writeHead(200).write("part");
      else if (url === "/silent") return;
      else outgoing.writeHead(200, { "x-method": method }).end(`${method} ${url} ${body}`);
    });
  };
  const keeping = createTcp((socket) => {
    socket.on("error", () => {}).once("data", () => socket.write("HTTP/1.1 204 No Content\r\n\r\n"));
  });

  const ports = {};
  for (const how of ["well", "stranger", "clear", "ends", "ahead"]) {
    const { server, heard } = mail(how);
    ports[how] = await listening(how, server, heard);
  }
  ports.quick = await listening("quick", quick, ahead);
  ports.secured = await listening("secured", createSecure({ key, cert }, (socket) => socket.end("220 secured\r\n")));
  ports.bye = await listening("bye", createTcp((socket) => socket.end("221 bye\r\n")));
  ports.silent = await listening("silent", createTcp((socket) => socket.on("error", () => {})));
  ports.web = await listening("web", createWeb(answering));
  ports.secureWeb = await listening("secureWeb", createSecureWeb({ key, cert }, answering));
  ports.keeping = await listening("keeping", keeping);

  // What the servers saw, for the script that asks: each list as it grew since it was last
  // asked for.
  const control = createWeb(async (incoming, outgoing) => {
    const [, what, name] = incoming.url.split("/");
    const open = () => new Promise((done) => servers[name].getConnections((_error, count) => done(count)));
    const told = what === "open" ? await open() : (what === "requests" ? requests : hearing[name]).splice(0);
    outgoing.writeHead(200, { connection: "close" }).end(JSON.stringify(told));
  });
  ports.control = await listening("control", control);

  // The module as it is, but for who looks a name up, which is the script's own.
  const source = readFileSync(join(import.meta.dirname, "../sockets.js"), "utf8");
  const [before, after, ...more] = source.split('"node:dns/promises"');
  if (after === undefined || more.length > 0) throw new Error("sockets.js looks names up through one import of node:dns/promises");
  writeFileSync(join(out, "lookup.mjs"), "export const lookup = (...asked) => globalThis.looked(...asked);\n");
  writeFileSync(join(out, "sockets.mjs"), `${before}"./lookup.mjs"${after}`);

  const env = {
    ...process.env,
    LUNARLIGHT_SOCKETS: JSON.stringify({ at: pathToFileURL(join(out, "sockets.mjs")).href, authority: readFileSync(join(out, "mail.pem"), "utf8"), ports, runtime }),
    // Whom Node and Bun trust beside their own; Deno is told by the script.
    NODE_EXTRA_CA_CERTS: join(out, "mail.pem"),
    // What weakens the runtime's own TLS weakens none of this.
    NODE_TLS_REJECT_UNAUTHORIZED: "0",
    NODE_NO_WARNINGS: "1",
  };
  const script = join(import.meta.dirname, "sockets-client.mjs");
  const client = spawn(command, [...given, script], { env, stdio: ["ignore", "pipe", "inherit"] });
  let answered = "";
  client.stdout.on("data", (part) => {
    answered += part;
  });
  process.exitCode = await new Promise((done, failed) => {
    client.once("error", failed).once("close", (code) => done(code ?? 1));
  });
  // What the script in that runtime found is what this one says.
  console.log(answered.trimEnd());
} finally {
  for (const server of Object.values(servers)) server.close();
  rmSync(out, { recursive: true });
}
process.exit();
