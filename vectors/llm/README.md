# `llm` vectors

What a request to a language model is written as for each provider, how each
provider's answer is read, which JSON Schemas every provider holds an answer
to, and how an answer is checked against one; what a model a host runs is
handed through its binding, and how what it hands back or throws is read;
and what TypeSafe's decision models are asked and how their answers are
read.

The requests and the answers are written from each provider's documented
examples; no key in them is real.

A case's kind is told by its first directory:

- `request/…`: `input` holds the API and `ask`, or `questions`. A Gemini
  model may be named as Gemini lists it, `models/<id>`, and is asked at
  `/models/<id>:generateContent` all the same. `expect` is `{ "ok": {
  "method", "url", "headers", "body" } }`: the request, its headers as
  `Name: value` in order with the key in full, and its body as the JSON it
  holds. Two bodies are the same where they say the same. A model a host
  runs is handed no request: for `workers-ai`, `expect` is `{ "ok": {
  "model", "inputs" } }`, the model and the JSON its binding is handed;
  for `spin`, `{ "ok": { "model", "prompt", "max_tokens", "temperature" }
  }`, the prompt and the parameters its `llm` interface is handed, the
  temperature `null` where none is set.
- `answer/…`: `input` holds the API, may hold `ask`, and holds `response`;
  or, for TypeSafe, holds `questions` and `response`; or, for a model a
  host runs, holds `answered`, what its binding handed back, and may hold
  `usage`, `{ "input", "output" }`, the tokens the host counted apart from
  it, or holds `thrown`, what its binding threw, in place of `answered`.
  `expect` is `{ "ok": { "value", "usage", "stop", "model" } }`: the JSON
  value the model wrote; the tokens counted, `{ "input", "output" }`, or
  `null` where the provider counted none; the provider's word for why the
  model stopped, or `null` where it gave none or gave something that is
  not a word, 1 to 64 ASCII letters, digits, `_`, `-` and `.`; and the
  model the provider says answered, or
  `null`. For TypeSafe, `expect` is `{ "ok": { "answers", "usage", "model"
  } }`: each answer by its question's id, as TypeSafe writes it but its
  `legend`, every number a probability, a confidence, a score or an edge
  as a JSON number, and a score's probabilities by the level's place.
- `schema/…`: `input` holds `schema` and may hold `name`. `expect` is `{
  "ok": true }` where the schema is taken.
- `check/…`: `input` holds `schema` and `value`. `expect` is `{ "ok": true
  }` where the value meets the schema, and otherwise the error, `at` and
  `keyword`: a property missing is at the first that its object's
  `required` lists, in the order it lists them, that the value lacks.

## The API

- `provider`: `anthropic`, `openai`, `chat`, `gemini`, `bedrock`,
  `typesafe`, `workers-ai` or `spin`.
- `base`: where the API is asked. Anthropic, OpenAI, Gemini and TypeSafe
  are at their public base where it is left out; a chat server is at
  `https://chat.example/v1` and Bedrock at
  `https://bedrock-runtime.us-east-1.amazonaws.com`. A chat server's base
  may be plain `http` to this machine; `http`, `true`, allows plain `http`
  to any host, a chat server's and Bedrock's from the API's making and
  another provider's once it is moved there. A model a host runs has no
  base, and is `unsupported` with one.
- `key`: the key, where the requests carry one; `key_header`: the header it
  goes in alone, in place of the provider's own way. A model a host runs
  is `unsupported` with a key.
- `chat_format`: how a chat server or Workers AI holds the answer to the
  schema: `json_schema`, a chat server's default, the schema under its
  name; `schema_alone`, Workers AI's default, the schema alone in
  `json_schema`, as Workers AI's JSON Mode writes it; `json_object`; or
  `told`.
- `schema_told`: what a model is told before the schema, in place of the
  default, `Answer with one JSON value, and nothing else, that meets this
  JSON Schema:`. The schema follows it on a line of its own, as RFC 8785
  writes it.
- `limits`: `{ "answer", "depth", "excerpt", "steps" }`, each left out for
  its default: 2 MiB, 64 deep, 300 characters and 4,194,304 steps. A depth
  is taken from 1 to 127, the deepest `serde_json` and most other readers
  read, and steps from 1. A check takes a step for each schema applied to
  a value of the answer; for each name of the schema looked up in an
  object of the answer, and each name of the answer looked up among the
  schema's, a step for each character of the name; for a string looked up
  in an `enum`, a step for each of its characters; and for any other value
  held to an `enum`, a step for each value it is compared with; each
  lookup at least one step.

## The ask

`ask` is
`{ "model", "system", "messages", "schema", "name", "max_tokens", "temperature" }`,
`system`, `name` and `temperature` left out where there are none.

Each message is `{ "role", "text", "images" }`: `role` is `user` or `model`,
and `images`, which may be left out, are each `{ "type", "base64" }`, `type`
one of `png`, `jpeg`, `gif` and `webp`. An `answer/` case that holds no
`ask` asks `test-model` one message of the user's, `Hello`, within 1024
tokens, held to:

```json
{
  "type": "object",
  "properties": { "answer": { "type": "string" } },
  "required": ["answer"],
  "additionalProperties": false
}
```

## The questions

`questions` is
`{ "model", "state", "questions", "images", "long_context" }`, `images` and
`long_context` left out where there are none. `state` is any JSON.

Each question is `{ "id", "type", "instructions", "options", "levels" }`:
`type` is `noul`, `choice`, `score` or `box`; `instructions` any JSON;
`options` a list of `[name, meaning]`, the meaning any JSON, a yes-or-no
question's named `true` and `false`; and `levels` a list of meanings, each
left out where there are none. Each image is
`{ "reference", "type", "base64" }`.

A request with an image or a `box` question carries
`TypeSafe-Danger-Zone-Images: true`, and one with `long_context`
`TypeSafe-Danger-Zone-Long-Context: true`; an image is sent as `png` or
`jpg`.

## A host's model

`answered` is what the binding handed back, written as `body` is: for
Workers AI the JSON it resolved to, and for Spin the text its model
generated, a string. Workers AI's models answer `{ "response", "usage" }`,
`response` the text or the JSON value itself, or a chat completion, read as
a chat server's. Spin's text is read from its first `{` to its last `}`.

`thrown` is the words the binding threw. Workers AI's are read by the number
it names the error with (`3040` overloaded, `3036` quota, `3006` context too
long, `3023`, `3041`, `5016`, `5018` and `5035` unauthorized, `3003`,
`3039`, `3042`, `5004`, `5005`, `5007`, `5019` and `5028` rejected),
`JSON Mode couldn't be met` is not JSON, and anything else is a failure on
its side.

Spin's are read by its case: `model-not-supported` and `invalid-input` are
rejected, and anything else is a failure on its side.

Either says a prompt is too long as a provider's message does.

## The response

`response` is `{ "status", "headers", "body" }`: `headers` a list of
`[name, value]`, which may be left out, and `body` a JSON value, written as
its compact JSON text, a string, which is the body as it is, or `null`,
which is a body longer than the request reads, beside `most_bytes`, the
most bytes of it that were read.

## Errors

An error is its kind, and an answer longer than is read names
`most_bytes` beside it too, the limit that held: the response's own where
its body was not kept, and the `limits`' where it was and is longer than
they read:

| Kind | Where |
|------|-------|
| `bad_url` | the base is not `https`, or plain `http` to a host allowed, or has a login, a query or a fragment |
| `bad_model` | the model's id is empty, `.`, `..`, longer than 512 bytes, or holds a control character, or, asked of Gemini, is empty, `.` or `..` once the `models/` Gemini lists it with is taken off |
| `bad_name` | the schema's name is not 1 to 64 ASCII letters, digits, `_` and `-` |
| `bad_schema` | the schema is outside the subset, beside `at`, the place in the schema as a JSON Pointer, and `keyword`, the keyword there |
| `bad_messages` | no message, the first or the last not the user's, two of one role after each other, an empty message, or an image in the model's |
| `bad_setting` | `max_tokens` of 0, or a temperature outside 0 to 2 |
| `bad_questions` | no question; an id empty or given twice; a choice of no option, more than 255, or two of one name or an empty one; a score of no level or more than 10; a yes-or-no question of an option but `true` and `false`, or either twice; a level of a choice or a yes-or-no question, an option of a score, or either of a box; the state, an instruction or a question's criteria nested deeper than 64; an image empty, or its reference empty, blank, longer than 1,024 bytes, given twice or found in no text, or the references longer than 65,536 bytes together |
| `unsupported` | a temperature asked of Anthropic; an `ask` of TypeSafe, or `questions` of any other; a base or a key for a model a host runs; more than one message, or an image, for Spin; an image TypeSafe does not read, of `gif` or `webp` |
| `unauthorized` | the provider refused the key |
| `rate_limited` | the provider's rate limit, beside `wait_ms` where it asked for a wait |
| `quota` | the account has spent what it may |
| `overloaded` | the provider is overloaded, beside `wait_ms` where it asked for a wait |
| `context_too_long` | the prompt is longer than the model takes |
| `rejected` | any other refusal of the request as it is written |
| `server_error` | the provider failed on its side |
| `too_long` | the answer is longer than is read |
| `too_deep` | the answer's JSON, or the model's, nests deeper than is read |
| `malformed` | the answer is not the JSON the provider's API writes |
| `refused` | the model, or the safety layer in front of it, declined |
| `cut_off` | the answer was cut off at its most tokens |
| `not_json` | what the model wrote is not one JSON value, or holds a key twice |
| `off_schema` | what the model wrote does not meet the schema, beside `at`, the place in it as a JSON Pointer, and `keyword`, the keyword it does not meet; or TypeSafe's answer to a question does not hold, beside `at`, the question's id as a JSON Pointer, and `keyword`: `required` where it has none, `type` where it is of another kind, or the field that is not one of the options offered, or not a number from 0 to 1 (`noul`, `choice`, `confidence`, `probabilities`, `box`), or a level past the last (`score`) |
| `too_costly` | what the model wrote takes more steps to check against the schema than `limits` take |

A place is never empty, so `at` is left out where it is the root, whose JSON
Pointer is the empty text, and `keyword` stands alone. A place in an answer
is made of the schema's property names and the indexes of arrays, never of a
key the model wrote: an object with a property the schema does not name is
off the schema at the object, by `additionalProperties`.

A schema is refused by `anyOf` where one value would be checked against more
than 256 of the schemas its unions offer, through every reference.

The subset of JSON Schema, and the reason for each part of it, is written
on `Schema` in `crates/lunarlight-llm/src/schema.rs`.
