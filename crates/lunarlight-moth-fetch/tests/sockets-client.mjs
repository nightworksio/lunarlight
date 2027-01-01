// What tests/sockets.mjs asks of sockets.js in the runtime it is run in, Node, Deno or
// Bun, over the servers that script started. Prints that it conforms, or each thing that
// was not as it is to be.
//
// `LUNARLIGHT_SOCKETS` holds where: `{ at, authority, ports, runtime }`, `at` the address
// of the copy of sockets.js whose lookup is this script's, `authority` the certificate its
// servers show, and `ports` those of the servers.
import tls from "node:tls";

const { at, authority, ports, runtime } = JSON.parse(process.env.LUNARLIGHT_SOCKETS);

if (runtime === "deno") tls.setDefaultCACertificates([...tls.getCACertificates("default"), authority]);

const failures = [];
const same = (what, found, expected) => {
  const [left, right] = [JSON.stringify(found), JSON.stringify(expected)];
  if (left !== right) failures.push(`${what}: ${left}, not ${right}`);
};
const holds = (what, found, part) => {
  if (!String(found).includes(part)) failures.push(`${what}: ${found}, without ${part}`);
};
const UNREFUSED = "it was not refused";
// What `promise` is refused with, or that it was not.
const refused = (promise) =>
  promise.then(
    () => UNREFUSED,
    (error) => String(error?.message ?? error),
  );
// That something was refused, in the words of the runtime's own, which are told for
// Node's alone.
const fails = (what, found, part) => holds(what, found === UNREFUSED ? "nothing" : `refused: ${found}`, runtime === "node" ? part : "refused: ");
const pause = (time) => new Promise((done) => setTimeout(done, time));

// What the servers saw: what `name` heard since it was last asked, how many connections
// it holds open, and the requests made since they were last asked for.
const seen = async (what) => (await fetch(`http://127.0.0.1:${ports.control}/${what}`)).json();

// The names of this test, each the addresses it stands for, in the order it is asked:
// every lookup is counted, and a name asked more often than it has answers is none.
const names = {
  "mail.test": [["127.0.0.1"]],
  "mail.test.": [["127.0.0.1"]],
  "other.test": [["127.0.0.1"]],
  "web.test": [["127.0.0.1"]],
};
const asked = [];
globalThis.looked = async (host) => {
  asked.push(host);
  const answer = names[host]?.length > 1 ? names[host].shift() : names[host]?.[0];
  if (answer === undefined) throw new Error(`getaddrinfo ENOTFOUND ${host}`);
  return answer.map((address) => ({ address, family: address?.includes(":") ? 6 : 4 }));
};
const { connect, outward } = await import(at);

const text = (bytes) => new TextDecoder().decode(bytes);
const bytes = (words) => new TextEncoder().encode(words);

// What is read next of `connection`, and the same once something was sent.
const read = async (connection) => {
  const reader = connection.readable.getReader();
  const { value, done } = await reader.read();
  reader.releaseLock();
  return done ? undefined : text(value);
};
const say = async (connection, words) => {
  const writer = connection.writable.getWriter();
  try {
    await writer.write(bytes(words));
  } finally {
    writer.releaseLock();
  }
};

// In the clear, by a text and by an object.
const port = ports.well;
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
  await seen("heard/well");
  const plain = connect(`${host}:${port}`, { secureTransport: "starttls" });
  same("the greeting before TLS", await read(plain), "220 ready\r\n");
  await say(plain, "STARTTLS\r\n");
  same("the server turns", await read(plain), "220 go on\r\n");
  const secure = plain.startTls(options);
  await secure.opened;
  await say(secure, "AUTH hunter2\r\n");
  same("an answer over TLS", await read(secure), "250 AUTH hunter2\r\n");
  same("what the server heard", await seen("heard/well"), ["STARTTLS\r\n", "AUTH hunter2\r\n"]);
  holds("the connection that turned carries nothing more", await refused(say(plain, "NOOP\r\n")), "TLS took");
  holds("nor turns again", await refused((async () => plain.startTls())()), "already");
  await secure.close();
}

// What ends the connection rather than go on: another name, a certificate nobody
// trusts, a server that goes on in the clear, and one that ends.
for (const [what, place, why] of [
  ["a certificate of another name", `other.test:${port}`, "other.test"],
  ["a certificate nobody trusts", `mail.test:${ports.stranger}`, "self-signed"],
  ["a server that speaks no TLS", `mail.test:${ports.clear}`, ""],
  ["a server that ends", `mail.test:${ports.ends}`, ""],
]) {
  const plain = connect(place, { secureTransport: "starttls" });
  await read(plain);
  await say(plain, "STARTTLS\r\n");
  await read(plain);
  const turned = async () => {
    const secure = plain.startTls();
    const sending = refused(say(secure, "AUTH hunter2\r\n"));
    const why = await refused(secure.opened);
    if (why === UNREFUSED) return;
    if ((await sending) === UNREFUSED) failures.push(`${what}: a secret was sent`);
    throw new Error(why);
  };
  fails(what, await refused(turned()), why);
}
if ((await seen("heard/clear")).some((words) => words.includes("hunter2"))) failures.push("a secret was sent in the clear");

// What was sent before TLS and not read, or is waited for, is never taken for what came
// over it.
{
  const ahead = connect(`mail.test:${ports.quick}`, { secureTransport: "starttls" });
  await read(ahead);
  await say(ahead, "NOOP\r\n");
  await pause(100);
  holds("what was sent ahead of TLS", await refused((async () => ahead.startTls())()), "more was received");
  holds("the connection is ended", await refused(read(ahead)), "closed");
  holds("nothing is written to it in the clear", await refused(say(ahead, "AUTH hunter2\r\n")), "TLS took");
  await ahead.closed;
  await pause(50);
  same("the server is told of its end", await seen("open/quick"), 0);
  same("and heard what came before alone", await seen("heard/quick"), ["NOOP\r\n"]);
  const waits = connect(`mail.test:${ports.quick}`, { secureTransport: "starttls" });
  await read(waits);
  const waiting = refused(read(waits));
  await pause(20);
  holds("a read that waits as TLS begins", await refused((async () => waits.startTls())()), "still waiting");
  holds("the read that waited", await waiting, "closed");
}
{
  const ahead = connect(`mail.test:${ports.ahead}`, { secureTransport: "starttls" });
  await read(ahead);
  await say(ahead, "STARTTLS\r\n");
  await read(ahead);
  await pause(100);
  holds("what came ahead of a handshake", await refused((async () => ahead.startTls())()), "more was received");
}

// Over TLS from the first byte.
{
  const secure = connect(`mail.test:${ports.secured}`, { secureTransport: "on" });
  same("TLS from the first byte", await read(secure), "220 secured\r\n");
  same("the end of a connection", await read(secure), undefined);
  fails("another name from the first byte", await refused(connect(`other.test:${ports.secured}`, { secureTransport: "on" }).opened), "other.test");
}

// A connection the other side ends is read to its end, however late it is read, and
// turns to no TLS after.
{
  const late = connect(`mail.test:${ports.bye}`, { secureTransport: "starttls" });
  same("what was said before the end", await read(late), "221 bye\r\n");
  await pause(50);
  same("the end", await read(late), undefined);
  holds("TLS after the end", await refused((async () => late.startTls())()), "closed before TLS began");
}

// One given up on: as it opens, and as TLS is agreed with a server that says nothing.
{
  const opening = connect(`mail.test:${port}`);
  const why = refused(opening.opened);
  await opening.close();
  fails("a connection given up on as it opens", await why, "aborted");
  for (const wait of [0, 50]) {
    const mute = connect(`mail.test:${ports.silent}`, { secureTransport: "starttls" });
    await mute.opened;
    const secure = mute.startTls();
    const unsecured = refused(secure.opened);
    if (wait) await pause(wait);
    await secure.close();
    fails(`one given up on ${wait} ms into TLS`, await unsecured, "aborted");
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
const { connect: dial, fetch: checked } = outward({
  mothPublic: (address) => {
    judged.push(address);
    // The glue takes a text, and its answer is no leave but where it is `true`.
    return address.startsWith("127.0.0.1") || undefined;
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
names["untold.test"] = [[undefined]];
holds("an address the runtime does not tell", await refused(dial(`untold.test:${port}`).opened), INWARD);
// A name that leads within at its second lookup: the first answer alone is connected to.
names["moves.test"] = [["127.0.0.1"], ["10.0.0.7"]];
asked.length = 0;
same("a name that moves", (await dial(`moves.test:${port}`).opened).remoteAddress, "127.0.0.1");
same("it is looked up once", asked, ["moves.test"]);
holds("and judged anew the next time", await refused(dial(`moves.test:${port}`).opened), INWARD);

if (runtime === "bun") {
  // It is refused by name, before anything is asked for.
  const before = asked.length;
  holds("a `fetch` in Bun", await refused(checked("http://web.test/")), "not for Bun");
  same("no name is looked up for it", asked.length, before);
} else {
  // What is refused in Bun is by its name.
  globalThis.Bun = {};
  holds("a `fetch` where Bun is", await refused(checked("http://web.test/")), "not for Bun");
  delete globalThis.Bun;

  // `fetch`, over servers that answer what they were asked and redirect.
  const web = `http://web.test:${ports.web}`;
  const secureWeb = `https://web.test:${ports.secureWeb}`;
  // The request made last.
  const last = async () => (await seen("requests")).at(-1);
  const went = (to, status, from = web) => `${from}/?${new URLSearchParams({ to, status })}`;

  const plain = await checked(new Request(`${web}/a?b=c#d`, { headers: { "x-sent": "é" } }));
  same("an answer", [plain.status, plain.url, plain.redirected, await plain.text()], [200, `${web}/a?b=c`, false, "GET /a?b=c "]);
  const first = (await last()).headers;
  same("what a request says of itself", [first.host, first["x-sent"], first.accept, first.connection], [new URL(web).host, "é", "*/*", "close"]);
  const posted = await checked(`${secureWeb}/b`, { method: "POST", body: "{}", headers: { "transfer-encoding": "chunked", host: "evil.test" } });
  same("a body over TLS", await posted.text(), "POST /b {}");
  const { headers: written } = await last();
  same("its length and its host", [written["content-length"], written.host], ["2", new URL(secureWeb).host]);
  same("the answer to a HEAD", [(await checked(`${web}/h`, { method: "HEAD" })).headers.get("x-method"), (await last()).method], ["HEAD", "HEAD"]);
  same("an answer with no body", (await checked(`${web}/none`)).body, null);
  same("a packed body", await (await checked(`${web}/gzip`)).text(), "packed");
  same("a body packed twice", await (await checked(`${web}/twice`)).text(), "packed");
  same("a body of an unknown coding", await (await checked(`${web}/odd`)).text(), "as it came");
  same("a body of a coding that is known and one that is not", await (await checked(`${web}/partly`)).text(), "as it came");
  same("each cookie", (await checked(`${web}/cookies`)).headers.getSetCookie(), ["a=1", "b=2"]);
  same("an answer with no body from a server that keeps on", (await checked(`http://web.test:${ports.keeping}/`)).status, 204);
  await pause(50);
  for (const server of ["web", "keeping"]) same(`no connection to ${server} is left open`, await seen(`open/${server}`), 0);
  fails("a certificate of another name", await refused(checked(`${secureWeb.replace("web.test", "other.test")}/`)), "other.test");

  // Redirects: each judged, followed as Fetch does, and handed over where the caller
  // follows them itself.
  const handed = await checked(went("/x", 302), { redirect: "manual" });
  same("a redirect that is the answer", [handed.status, handed.headers.get("location"), await handed.text()], [302, "/x", "moved"]);
  holds("a redirect that is an error", await refused(checked(went("/x", 302), { redirect: "error" })), "answered with a redirect");
  const followed = await checked(went("/x", 302));
  same("a redirect that is followed", [followed.url, followed.redirected, await followed.text()], [`${web}/x`, true, "GET /x "]);
  for (const inward of ["http://inner.test/", "http://both.test/", "http://10.0.0.7/", "http://[::1]/", "http://[::ffff:7f00:1]/", "http://0x0a000007/", "http://167772167/"]) {
    holds(`a request for ${inward}`, await refused(checked(inward)), INWARD);
    holds(`a redirect to ${inward}`, await refused(checked(went(inward, 302))), INWARD);
  }
  names["turns.test"] = [["127.0.0.1"], ["10.0.0.7"]];
  const turns = web.replace("web.test", "turns.test");
  holds("a name that leads within by the time of a redirect", await refused(checked(went(`${turns}/x`, 302, turns))), INWARD);
  for (const [to, why] of [["ftp://web.test/", "not one of HTTP"], ["http://ada:hunter2@web.test/", "names a user"], ["http://[", "no URL"]]) {
    const said = await refused(checked(went(to, 302)));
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
    await checked(went("/x", status), { method, body: method === "HEAD" ? undefined : "{}", headers: { "content-type": "application/json" } });
    const made = await last();
    same(`a ${method} redirected by ${status}`, [made.method, made.body], [then, body]);
    if (then === "GET") same(`its content-type after ${status}`, made.headers["content-type"], undefined);
  }
  const credentials = { headers: { authorization: "Bearer hunter2", cookie: "a=1", "x-kept": "1" } };
  await checked(went("/x", 302), credentials);
  same("a credential at its own origin", (await last()).headers.authorization, "Bearer hunter2");
  await checked(went(`${secureWeb}/x`, 302), credentials);
  const sent = (await last()).headers;
  same("no credential at another", [sent.authorization, sent.cookie, sent["x-kept"]], [undefined, undefined, "1"]);
  let around = "/x";
  for (let hop = 0; hop < 21; hop += 1) around = `/?${new URLSearchParams({ to: around })}`;
  holds("a request redirected without end", await refused(checked(`${web}${around}`)), "redirected too often");
  const twenty = new URL(around, web).searchParams.get("to");
  same("one redirected twenty times", (await checked(`${web}${twenty}`)).status, 200);

  // Giving up: before it is sent, while it waits, and as its body is read.
  const gone = new Error("given up");
  holds("a request given up on before", await refused(checked(web, { signal: AbortSignal.abort(gone) })), "given up");
  for (const path of ["/silent", "/slow"]) {
    const aborter = new AbortController();
    setTimeout(() => aborter.abort(gone), 50);
    const why = await refused(checked(`${web}${path}`, { signal: aborter.signal }).then((answer) => answer.text()));
    if (why === UNREFUSED) failures.push(`${path} was not given up on`);
  }
}

console.log(failures.length === 0 ? "it conforms" : failures.join("\n"));
process.exit(failures.length === 0 ? 0 : 1);
