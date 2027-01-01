// sockets.js, over servers of this script's own: a connection in the clear, over TLS and
// turned to TLS in place; what one that turns refuses, where the server speaks no TLS,
// sent more before it or shows a certificate of another name; and the `connect` and the
// `fetch` that reach allowed addresses alone, a name looked up once and each redirect
// judged anew. The glue's rules are stood in for, as node.mjs asks the real ones.
//
// It needs Node, and `openssl`, which makes the certificate the servers show. Prints that
// it conforms, or each thing that was not as it is to be.
import { execFileSync } from "node:child_process";
import dns from "node:dns/promises";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer as createWeb } from "node:http";
import { createServer as createSecureWeb } from "node:https";
import { syncBuiltinESMExports } from "node:module";
import { createServer as createTcp } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer as createSecure, getCACertificates, setDefaultCACertificates, TLSSocket } from "node:tls";
import { brotliCompressSync, gzipSync } from "node:zlib";

import { said } from "../../lunarlight-moth/tests/hosts.mjs";

const failures = [];
const same = (what, found, expected) => {
  const [left, right] = [JSON.stringify(found), JSON.stringify(expected)];
  if (left !== right) failures.push(`${what}: ${left}, not ${right}`);
};
const holds = (what, found, part) => {
  if (!String(found).includes(part)) failures.push(`${what}: ${found}, without ${part}`);
};
// What `promise` is refused with, or that it was not.
const refused = (promise) =>
  promise.then(
    () => "it was not refused",
    (error) => error.message,
  );

// The names of this test, each the addresses it stands for, in the order it is asked:
// every lookup is counted, and a name asked more often than it has answers is none.
const names = {};
const asked = [];
dns.lookup = async (host, options) => {
  asked.push(host);
  const answer = names[host]?.length > 1 ? names[host].shift() : names[host]?.[0];
  if (answer === undefined) throw new Error(`getaddrinfo ENOTFOUND ${host}`);
  const found = answer.map((address) => ({ address, family: address.includes(":") ? 6 : 4 }));
  return options.all ? found : found[0];
};
syncBuiltinESMExports();
const { connect, outward } = await import("../sockets.js");

const out = mkdtempSync(join(tmpdir(), "lunarlight-"));
const servers = [];
// The port `server` listens on, on this machine.
const listening = async (server) => {
  servers.push(server);
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return server.address().port;
};
const text = (bytes) => new TextDecoder().decode(bytes);
const bytes = (words) => new TextEncoder().encode(words);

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
  setDefaultCACertificates([...getCACertificates("default"), cert.toString()]);
  // What weakens Node's own TLS weakens none of this.
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
  process.removeAllListeners("warning");

  names["mail.test"] = [["127.0.0.1"]];
  names["mail.test."] = [["127.0.0.1"]];
  names["other.test"] = [["127.0.0.1"]];
  names["web.test"] = [["127.0.0.1"]];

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

  // What is read next of `connection`, and the same once something was sent.
  const read = async (connection) => {
    const reader = connection.readable.getReader();
    const { value, done } = await reader.read();
    reader.releaseLock();
    return done ? undefined : text(value);
  };
  const say = async (connection, words) => {
    const writer = connection.writable.getWriter();
    await writer.write(bytes(words));
    writer.releaseLock();
  };

  // In the clear, by a text and by an object.
  const { server, heard } = mail("well");
  const port = await listening(server);
  for (const place of [`mail.test:${port}`, { hostname: "mail.test", port }, `127.0.0.1:${port}`]) {
    const plain = connect(place, { secureTransport: "off" });
    same("where a connection is open to", (await plain.opened).remoteAddress, "127.0.0.1");
    same("the greeting", await read(plain), "220 ready\r\n");
    await say(plain, "NOOP\r\n");
    same("an answer", await read(plain), "250 NOOP\r\n");
    holds("one that was not opened to turn", await refused((async () => plain.startTls())()), "not opened to turn");
    await plain.close();
    same("a connection that was closed", await plain.closed, undefined);
    holds("a read of one that was closed", await refused(read(plain)), "closed");
  }
  same("a name is looked up once for each connection", asked, ["mail.test", "mail.test"]);

  // Turned to TLS in place.
  for (const [host, options] of [["mail.test", undefined], ["mail.test.", undefined], ["127.0.0.1", undefined], ["other.test", { expectedServerHostname: "mail.test" }]]) {
    heard.length = 0;
    const plain = connect(`${host}:${port}`, { secureTransport: "starttls" });
    same("the greeting before TLS", await read(plain), "220 ready\r\n");
    await say(plain, "STARTTLS\r\n");
    same("the server turns", await read(plain), "220 go on\r\n");
    const secure = plain.startTls(options);
    await secure.opened;
    await say(secure, "AUTH hunter2\r\n");
    same("an answer over TLS", await read(secure), "250 AUTH hunter2\r\n");
    same("what the server heard", heard, ["STARTTLS\r\n", "AUTH hunter2\r\n"]);
    holds("the connection that turned carries nothing more", await refused(say(plain, "NOOP\r\n")), "TLS took");
    holds("nor turns again", await refused((async () => plain.startTls())()), "already");
    await secure.close();
  }

  // What ends the connection rather than go on: another name, a certificate nobody
  // trusts, a server that goes on in the clear, and one that ends.
  const strange = await listening(mail("stranger").server);
  const clear = mail("clear");
  const clearly = await listening(clear.server);
  const ending = await listening(mail("ends").server);
  for (const [what, place, why] of [
    ["a certificate of another name", `other.test:${port}`, "other.test"],
    ["a certificate nobody trusts", `mail.test:${strange}`, "self-signed"],
    ["a server that speaks no TLS", `mail.test:${clearly}`, ""],
    ["a server that ends", `mail.test:${ending}`, ""],
  ]) {
    const plain = connect(place, { secureTransport: "starttls" });
    await read(plain);
    await say(plain, "STARTTLS\r\n");
    await read(plain);
    const turned = async () => {
      const secure = plain.startTls();
      const sending = refused(say(secure, "AUTH hunter2\r\n"));
      const why = await refused(secure.opened);
      if ((await sending) === "it was not refused") failures.push(`${what}: a secret was sent`);
      throw new Error(why);
    };
    const said = await refused(turned());
    if (said === "it was not refused") failures.push(`${what}: TLS began`);
    holds(what, said, why);
  }
  if (clear.heard.some((words) => words.includes("hunter2"))) failures.push("a secret was sent in the clear");

  // What was sent before TLS and not read, or is waited for, is never taken for what came
  // over it.
  {
    const quick = createTcp((socket) => {
      socket.on("error", () => {});
      socket.write("220 go on\r\n");
      socket.once("data", () => socket.write("250 forged\r\n"));
    });
    const quickly = await listening(quick);
    const ahead = connect(`mail.test:${quickly}`, { secureTransport: "starttls" });
    await read(ahead);
    await say(ahead, "NOOP\r\n");
    await new Promise((done) => setTimeout(done, 100));
    holds("what was sent ahead of TLS", await refused((async () => ahead.startTls())()), "more was received");
    holds("the connection is ended", await refused(read(ahead)), "closed");
    const waits = connect(`mail.test:${quickly}`, { secureTransport: "starttls" });
    await read(waits);
    const waiting = refused(read(waits));
    await new Promise((done) => setTimeout(done, 20));
    holds("a read that waits as TLS begins", await refused((async () => waits.startTls())()), "still waiting");
    holds("the read that waited", await waiting, "closed");
  }
  {
    const ahead = connect(`mail.test:${await listening(mail("ahead").server)}`, { secureTransport: "starttls" });
    await read(ahead);
    await say(ahead, "STARTTLS\r\n");
    await read(ahead);
    await new Promise((done) => setTimeout(done, 100));
    holds("what came ahead of a handshake", await refused((async () => ahead.startTls())()), "more was received");
  }

  // Over TLS from the first byte.
  {
    const secured = createSecure({ key, cert }, (socket) => socket.end("220 secured\r\n"));
    const at = await listening(secured);
    const secure = connect(`mail.test:${at}`, { secureTransport: "on" });
    same("TLS from the first byte", await read(secure), "220 secured\r\n");
    same("the end of a connection", await read(secure), undefined);
    holds("another name from the first byte", await refused(connect(`other.test:${at}`, { secureTransport: "on" }).opened), "other.test");
  }

  // A connection the other side ends is read to its end, however late it is read, and
  // turns to no TLS after.
  {
    const ends = await listening(createTcp((socket) => socket.end("221 bye\r\n")));
    const late = connect(`mail.test:${ends}`, { secureTransport: "starttls" });
    same("what was said before the end", await read(late), "221 bye\r\n");
    await new Promise((done) => setTimeout(done, 50));
    same("the end", await read(late), undefined);
    holds("TLS after the end", await refused((async () => late.startTls())()), "closed before TLS began");
  }

  // One given up on: as it opens, and as TLS is agreed with a server that says nothing.
  {
    const opening = connect(`mail.test:${port}`);
    const why = refused(opening.opened);
    await opening.close();
    holds("a connection given up on as it opens", await why, "aborted");
    const silent = await listening(createTcp(() => {}));
    for (const wait of [0, 50]) {
      const mute = connect(`mail.test:${silent}`, { secureTransport: "starttls" });
      await mute.opened;
      const secure = mute.startTls();
      const unsecured = refused(secure.opened);
      if (wait) await new Promise((done) => setTimeout(done, wait));
      await secure.close();
      holds(`one given up on ${wait} ms into TLS`, await unsecured, "aborted");
      await mute.closed;
    }
  }

  // What is no place, and a place nobody answers at.
  for (const place of ["mail.test", "mail.test:0", "mail.test:65536", "::1:25", "a:b:1", { hostname: "mail.test" }, undefined]) {
    holds(`a place of ${JSON.stringify(place)}`, await refused((async () => connect(place))()), "a host and a port");
  }
  holds("a transport there is none of", await refused((async () => connect("mail.test:25", { secureTransport: "maybe" }))()), "off, on or starttls");
  holds("a name of no address", await refused(connect("nowhere.test:25").opened), "ENOTFOUND");
  names["empty.test"] = [[]];
  holds("a name that stands for nothing", await refused(connect("empty.test:25").opened), "no address");

  // Outward: this machine's IPv4 address stands for the internet, and nothing else does.
  const judged = [];
  const { connect: dial, fetch } = outward({
    mothPublic: (address) => {
      judged.push(address);
      return address === "127.0.0.1";
    },
  });
  const INWARD = "not out on the internet";
  same("an allowed place", (await dial(`mail.test:${port}`).opened).remoteAddress, "127.0.0.1");
  same("each address is judged as it is looked up and as it is connected to", judged, ["127.0.0.1", "127.0.0.1"]);
  names["inner.test"] = [["10.0.0.7"]];
  names["both.test"] = [["127.0.0.1", "10.0.0.7"]];
  for (const host of ["inner.test", "both.test", "10.0.0.7", "[::1]", "[::ffff:127.0.0.1]"]) {
    const why = await refused(dial(`${host}:${port}`).opened);
    holds(`a dial to ${host}`, why, INWARD);
    if (why.includes("10.0.0.7")) failures.push(`the refusal names the address: ${why}`);
  }
  // A name that leads within at its second lookup: the first answer alone is connected to.
  names["moves.test"] = [["127.0.0.1"], ["10.0.0.7"]];
  asked.length = 0;
  same("a name that moves", (await dial(`moves.test:${port}`).opened).remoteAddress, "127.0.0.1");
  same("it is looked up once", asked, ["moves.test"]);
  holds("and judged anew the next time", await refused(dial(`moves.test:${port}`).opened), INWARD);

  // `fetch`, over servers that answer what they were asked and redirect.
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
  const webServer = createWeb(answering);
  const web = `http://web.test:${await listening(webServer)}`;
  const secureWeb = `https://web.test:${await listening(createSecureWeb({ key, cert }, answering))}`;
  const went = (to, status, from = web) => `${from}/?${new URLSearchParams({ to, status })}`;

  const plain = await fetch(new Request(`${web}/a?b=c#d`, { headers: { "x-sent": "é" } }));
  same("an answer", [plain.status, plain.url, plain.redirected, await plain.text()], [200, `${web}/a?b=c`, false, "GET /a?b=c "]);
  const first = requests.at(-1).headers;
  same("what a request says of itself", [first.host, first["x-sent"], first.accept, first.connection], [new URL(web).host, "é", "*/*", "close"]);
  const posted = await fetch(`${secureWeb}/b`, { method: "POST", body: "{}", headers: { "transfer-encoding": "chunked", host: "evil.test" } });
  same("a body over TLS", await posted.text(), "POST /b {}");
  same("its length and its host", [requests.at(-1).headers["content-length"], requests.at(-1).headers.host], ["2", new URL(secureWeb).host]);
  same("the answer to a HEAD", [(await fetch(`${web}/h`, { method: "HEAD" })).headers.get("x-method"), requests.at(-1).method], ["HEAD", "HEAD"]);
  same("an answer with no body", (await fetch(`${web}/none`)).body, null);
  same("a packed body", await (await fetch(`${web}/gzip`)).text(), "packed");
  same("a body packed twice", await (await fetch(`${web}/twice`)).text(), "packed");
  same("a body of an unknown coding", await (await fetch(`${web}/odd`)).text(), "as it came");
  same("a body of a coding that is known and one that is not", await (await fetch(`${web}/partly`)).text(), "as it came");
  same("each cookie", (await fetch(`${web}/cookies`)).headers.getSetCookie(), ["a=1", "b=2"]);
  const keeping = createTcp((socket) => {
    socket.on("error", () => {}).once("data", () => socket.write("HTTP/1.1 204 No Content\r\n\r\n"));
  });
  same("an answer with no body from a server that keeps on", (await fetch(`http://web.test:${await listening(keeping)}/`)).status, 204);
  await new Promise((done) => setTimeout(done, 50));
  for (const server of [webServer, keeping]) {
    same("no connection is left open", await new Promise((done) => server.getConnections((_error, open) => done(open))), 0);
  }
  holds("a certificate of another name", await refused(fetch(`${secureWeb.replace("web.test", "other.test")}/`)), "other.test");

  // Redirects: each judged, followed as Fetch does, and handed over where the caller
  // follows them itself.
  const handed = await fetch(went("/x", 302), { redirect: "manual" });
  same("a redirect that is the answer", [handed.status, handed.headers.get("location"), await handed.text()], [302, "/x", "moved"]);
  holds("a redirect that is an error", await refused(fetch(went("/x", 302), { redirect: "error" })), "answered with a redirect");
  const followed = await fetch(went("/x", 302));
  same("a redirect that is followed", [followed.url, followed.redirected, await followed.text()], [`${web}/x`, true, "GET /x "]);
  for (const inward of ["http://inner.test/", "http://both.test/", "http://10.0.0.7/", "http://[::1]/", "http://[::ffff:7f00:1]/", "http://0x0a000007/", "http://167772167/"]) {
    holds(`a request for ${inward}`, await refused(fetch(inward)), INWARD);
    holds(`a redirect to ${inward}`, await refused(fetch(went(inward, 302))), INWARD);
  }
  names["turns.test"] = [["127.0.0.1"], ["10.0.0.7"]];
  const turns = web.replace("web.test", "turns.test");
  holds("a name that leads within by the time of a redirect", await refused(fetch(went(`${turns}/x`, 302, turns))), INWARD);
  for (const [to, why] of [["ftp://web.test/", "not one of HTTP"], ["http://ada:hunter2@web.test/", "names a user"], ["http://[", "no URL"]]) {
    const said = await refused(fetch(went(to, 302)));
    holds(`a redirect to ${to}`, said, why);
    if (said.includes("hunter2")) failures.push(`the refusal quotes a login: ${said}`);
  }
  for (const [status, method, then, body] of [
    [301, "POST", "GET", ""],
    [302, "POST", "GET", ""],
    [303, "PUT", "GET", ""],
    [303, "HEAD", "HEAD", ""],
    [307, "POST", "POST", "{}"],
    [308, "PUT", "PUT", "{}"],
    [302, "PUT", "PUT", "{}"],
  ]) {
    await fetch(went("/x", status), { method, body: method === "HEAD" ? undefined : "{}", headers: { "content-type": "application/json" } });
    const last = requests.at(-1);
    same(`a ${method} redirected by ${status}`, [last.method, last.body], [then, body]);
    if (then === "GET") same(`its content-type after ${status}`, last.headers["content-type"], undefined);
  }
  const credentials = { headers: { authorization: "Bearer hunter2", cookie: "a=1", "x-kept": "1" } };
  await fetch(went("/x", 302), credentials);
  same("a credential at its own origin", requests.at(-1).headers.authorization, "Bearer hunter2");
  await fetch(went(`${secureWeb}/x`, 302), credentials);
  const sent = requests.at(-1).headers;
  same("no credential at another", [sent.authorization, sent.cookie, sent["x-kept"]], [undefined, undefined, "1"]);
  let around = "/x";
  for (let hop = 0; hop < 21; hop += 1) around = `/?${new URLSearchParams({ to: around })}`;
  holds("a request redirected without end", await refused(fetch(`${web}${around}`)), "redirected too often");
  const twenty = new URL(around, web).searchParams.get("to");
  same("one redirected twenty times", (await fetch(`${web}${twenty}`)).status, 200);

  // Giving up: before it is sent, while it waits, and as its body is read.
  const gone = new Error("given up");
  holds("a request given up on before", await refused(fetch(web, { signal: AbortSignal.abort(gone) })), "given up");
  for (const path of ["/silent", "/slow"]) {
    const aborter = new AbortController();
    setTimeout(() => aborter.abort(gone), 50);
    const why = await refused(fetch(`${web}${path}`, { signal: aborter.signal }).then((answer) => answer.text()));
    if (why === "it was not refused") failures.push(`${path} was not given up on`);
  }
} finally {
  for (const server of servers) server.close();
  rmSync(out, { recursive: true });
}
said(failures);
process.exit();
