# `llm` vectors

What a request to a language model is written as for each provider, how
each provider's answer is read, which JSON Schemas every provider holds an
answer to, and how an answer is checked against one. The requests and the
answers are written from each provider's documented examples; no key in
them is real.

A case's kind is told by its first directory:

- `request/…`: `input` holds the API and `ask`. A Gemini model may be
  named as Gemini lists it, `models/<id>`, and is asked at
  `/models/<id>:generateContent` all the same. `expect` is `{ "ok": {
  "method", "url", "headers", "body" } }`: the request, its headers as
  `Name: value` in order with the key in full, and its body as the JSON it
  holds. Two bodies are the same where they say the same.
- `answer/…`: `input` holds the API, may hold `ask`, and holds `response`.
  `expect` is `{ "ok": { "value", "usage", "stop", "model" } }`: the JSON
  value the model wrote; the tokens counted, `{ "input", "output" }`, or
  `null` where the provider counted none; the provider's word for why the
  model stopped, or `null` where it gave none or gave something that is
  not a word, 1 to 64 ASCII letters, digits, `_`, `-` and `.`; and the
  model the provider says answered, or
  `null`.
- `schema/…`: `input` holds `schema` and may hold `name`. `expect` is `{
  "ok": true }` where the schema is taken.
- `check/…`: `input` holds `schema` and `value`. `expect` is `{ "ok": true
  }` where the value meets the schema.

## The API

- `provider`: `anthropic`, `openai`, `chat`, `gemini` or `bedrock`.
- `base`: where the API is asked. Anthropic, OpenAI and Gemini are at their
  public base where it is left out; a chat server is at
  `https://chat.example/v1` and Bedrock at
  `https://bedrock-runtime.us-east-1.amazonaws.com`. A chat server's base
  may be plain `http` to this machine; `http`, `true`, allows plain `http`
  to any host.
- `key`: the key, where the requests carry one; `key_header`: the header it
  goes in alone, in place of the provider's own way.
- `chat_format`: `json_schema`, the default, `json_object` or `told`.
- `schema_told`: what a model is told before the schema, in place of the
  default, `Answer with one JSON value, and nothing else, that meets this
  JSON Schema:`. The schema follows it on a line of its own, as RFC 8785
  writes it.
- `limits`: `{ "answer", "depth", "excerpt", "steps" }`, each left out for
  its default: 2 MiB, 64 deep, 300 characters and 4,194,304 steps. A depth
  is taken from 1 to 127, the deepest `serde_json` and most other readers
  read, and steps from 1; a check takes a step for each value of the
  answer each time it is checked against a schema.

## The ask

`ask` is `{ "model", "system", "messages", "schema", "name",
"max_tokens", "temperature" }`, `system`, `name` and `temperature` left
out where there are none. Each message is `{ "role", "text", "images" }`:
`role` is `user` or `model`, and `images`, which may be left out, are each
`{ "type", "base64" }`, `type` one of `png`, `jpeg`, `gif` and `webp`.
An `answer/` case that holds no `ask` asks `test-model` one message of the
user's, `Hello`, within 1024 tokens, held to:

```json
{
  "type": "object",
  "properties": { "answer": { "type": "string" } },
  "required": ["answer"],
  "additionalProperties": false
}
```

## The response

`response` is `{ "status", "headers", "body" }`: `headers` a list of
`[name, value]`, which may be left out, and `body` a JSON value, written as
its compact JSON text, a string, which is the body as it is, or `null`,
which is a body longer than the request reads.

## Errors

An error is its kind:

| Kind | Where |
|------|-------|
| `bad_url` | the base is not `https`, or plain `http` to a host allowed, or has a login, a query or a fragment |
| `bad_model` | the model's id is empty, `.`, `..`, longer than 512 bytes, or holds a control character, or, asked of Gemini, is empty, `.` or `..` once the `models/` Gemini lists it with is taken off |
| `bad_name` | the schema's name is not 1 to 64 ASCII letters, digits, `_` and `-` |
| `bad_schema` | the schema is outside the subset, beside `at`, the place in the schema as a JSON Pointer, and `keyword`, the keyword there |
| `bad_messages` | no message, the first or the last not the user's, two of one role after each other, an empty message, or an image in the model's |
| `bad_setting` | `max_tokens` of 0, or a temperature outside 0 to 2 |
| `unsupported` | a temperature asked of Anthropic |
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
| `off_schema` | what the model wrote does not meet the schema, beside `at`, the place in it as a JSON Pointer, and `keyword`, the keyword it does not meet |
| `too_costly` | what the model wrote takes more steps to check against the schema than `limits` take |

A place is never empty, so `at` is left out where it is the root, whose
JSON Pointer is the empty text, and `keyword` stands alone. A place in an
answer is made of the schema's property names and the indexes of arrays,
never of a key the model wrote: an object with a property the schema
does not name is off the schema at the object, by `additionalProperties`.
A schema is refused by `anyOf` where one value would be checked against
more than 256 of the schemas its unions offer, through every reference.

The subset of JSON Schema, and the reason for each part of it, is written
on `Schema` in `crates/lunarlight-llm/src/schema.rs`.
