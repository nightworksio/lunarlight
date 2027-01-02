// Builds the example `conformance`, the application every host is held to, as a Lambda
// function, runs it in Lambda's runtime interface emulator, and asks it the shared
// suite of vectors/moth/hosts/ as an HTTP API sends a function its requests: each one
// an event of payload 2.0 invoked through the emulator, and each answer read back from
// the function's response. Prints that it conforms, or each answer that was not the one
// its case expects.
//
// It needs `aws-lambda-rie` on the PATH, and DynamoDB Local at the host and port
// LUNARLIGHT_TEST_DYNAMODB holds, where the function keeps its rate limit's buckets in
// the table `conformance`, which is made here as the store's documentation says.
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { join } from "node:path";

import { ANSWERED, conform, heard, hello, panicked, panickedLater, said, started, told } from "../../lunarlight-moth/tests/hosts.mjs";

const dynamodb = process.env.LUNARLIGHT_TEST_DYNAMODB;
if (!dynamodb) throw new Error("LUNARLIGHT_TEST_DYNAMODB is not set");

// The table, made as lunarlight-store-dynamodb's documentation says: DynamoDB Local
// takes any signature.
const made = await fetch(`http://${dynamodb}/`, {
  method: "POST",
  headers: {
    "x-amz-target": "DynamoDB_20120810.CreateTable",
    "content-type": "application/x-amz-json-1.0",
    authorization:
      "AWS4-HMAC-SHA256 Credential=lunarlight/20260101/eu-west-1/dynamodb/aws4_request, SignedHeaders=host, Signature=0",
  },
  body: JSON.stringify({
    TableName: "conformance",
    BillingMode: "PAY_PER_REQUEST",
    AttributeDefinitions: ["pk", "sk"].map((name) => ({ AttributeName: name, AttributeType: "S" })),
    KeySchema: [
      { AttributeName: "pk", KeyType: "HASH" },
      { AttributeName: "sk", KeyType: "RANGE" },
    ],
  }),
});
const answered = await made.text();
if (made.status !== 200 && !answered.includes("ResourceInUse")) {
  throw new Error(`the table was not made: ${answered}`);
}

const crate = join(import.meta.dirname, "..");
const built = execFileSync("cargo", ["build", "--locked", "--example", "conformance", "--message-format", "json"], {
  cwd: crate,
  encoding: "utf8",
  maxBuffer: 2 ** 30,
  stdio: ["ignore", "pipe", "inherit"],
});
const program = built
  .split("\n")
  .filter((line) => line.startsWith("{"))
  .map((line) => JSON.parse(line))
  .find((message) => message.reason === "compiler-artifact" && message.target?.name === "conformance")?.executable;
if (!program) throw new Error("cargo built no example `conformance`");

// The emulator, told to listen on `port`, with the function as its program.
let emulator;
let log;
const emulated = (port) => {
  emulator = spawn("aws-lambda-rie", ["--runtime-interface-emulator-address", `127.0.0.1:${port}`, program], {
    env: {
      ...process.env,
      AWS_REGION: "eu-west-1",
      AWS_ACCESS_KEY_ID: "lunarlight",
      AWS_SECRET_ACCESS_KEY: "lunarlight",
      AWS_ENDPOINT_URL_DYNAMODB: `http://${dynamodb}`,
    },
    // The emulator writes a START, END and REPORT line of each invocation, which go
    // where the script's failures go: its stdout says that the suite conforms, and
    // nothing else.
    stdio: ["ignore", "pipe", "pipe"],
  });
  log = heard(emulator);
  return emulator;
};

// The event of payload 2.0 an HTTP API sends for `request`, from 127.0.0.1: a cookie
// in `cookies`, each other header by its name in lower case, its values joined by
// commas.
const event = ({ method, path, headers, body }) => {
  const [rawPath, rawQueryString = ""] = path.split("?");
  const cookies = [];
  const named = {};
  for (const [name, value] of headers) {
    const lower = name.toLowerCase();
    if (lower === "cookie") cookies.push(...value.split("; "));
    else named[lower] = lower in named ? `${named[lower]},${value}` : value;
  }
  return {
    version: "2.0",
    routeKey: "$default",
    rawPath,
    rawQueryString,
    ...(cookies.length > 0 ? { cookies } : {}),
    headers: named,
    requestContext: {
      http: { method, path: rawPath, protocol: "HTTP/1.1", sourceIp: "127.0.0.1", userAgent: "conformance" },
      requestId: randomUUID(),
      routeKey: "$default",
      stage: "$default",
      timeEpoch: Date.now(),
    },
    // A body that is no text is in base64, as the gateway writes one.
    body: Buffer.isBuffer(body) ? body.toString("base64") : body,
    isBase64Encoded: Buffer.isBuffer(body),
  };
};

// A way to invoke the function, through the emulator at `port`, with the event of a
// request, and to read its answer.
const through = (port) => async (request) => {
  const invoked = await fetch(`http://127.0.0.1:${port}/2015-03-31/functions/function/invocations`, {
    method: "POST",
    body: JSON.stringify(event(request)),
    signal: AbortSignal.timeout(ANSWERED),
  });
  const answer = JSON.parse(await invoked.text());
  if (typeof answer.statusCode !== "number") throw new Error(`the function answered ${JSON.stringify(answer)}`);
  const coding = answer.headers?.["content-encoding"];
  const body = told(coding, Buffer.from(answer.body ?? "", answer.isBase64Encoded ? "base64" : "utf8"));
  // Each cookie an answer sets is beside its headers in the payload, and a header
  // of its own to a client.
  const cookies = (answer.cookies ?? []).map((cookie) => ["set-cookie", cookie]);
  return { status: answer.statusCode, headers: [...Object.entries(answer.headers ?? {}), ...cookies], ...body };
};

// The shared suite, and after it a panic, whose line Lambda keeps with the function's log.
const asked = async (port, held) => {
  const send = through(port);
  return [...(await conform(send, held)), ...(await panicked(send, log)), ...(await panickedLater(send))];
};

// The emulator on a free port, started again on another where it ends before the
// function answers.
try {
  const { port, gone } = await started(emulated, (port) => hello(through(port)));
  said(await Promise.race([asked(port, { streams: false, holds: false, files: false, leave: false }), gone]));
} finally {
  emulator?.kill();
}
