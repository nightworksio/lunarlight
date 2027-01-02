# lunarlight-llm

Layer 2, engines: requests to language models that answer within a JSON
schema, for Anthropic, `OpenAI`, chat-completions servers, Gemini,
Bedrock, and the models Workers AI and Spin run beside their caller;
questions to `TypeSafe`'s decision models; and each answer read as one
answer or a refusal of a known kind.

Nothing here sends a request. A `Call` is the request a provider's API
reads and the reading of what it answers, so the same code runs on any
client, in any runtime and against a recording.

`lunarlight-http`'s `run` sends it through an
`Http`, and a caller that sends in its own way,
or signs a Bedrock request first, takes its `request`
and hands the answer to `read`.

```rust
use lunarlight_llm::{Api, Ask, Message, Schema};
use lunarlight_secret::Secret;
use serde_json::json;

let schema = Schema::new(json!({
    "type": "object",
    "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
    "required": ["priority"],
    "additionalProperties": false
}))?;
let ask = Ask::new("claude-opus-5-5", schema, 256)
    .system("Say how urgent the issue the user sends is.")
    .message(Message::user("The site is down."));
let call = Api::anthropic()
    .key(Secret::new("test-key".to_owned()))?
    .call(&ask)?;
assert_eq!(
    call.request().url.expose().as_str(),
    "https://api.anthropic.com/v1/messages"
);
// `lunarlight_http::run(call, &client).await?.value()` is the answer.
```

A model a host runs beside its caller, Workers AI's through a Worker's
binding and Spin's through its `llm` interface, is reached with no URL:
`Api::infer` writes an `Inference`, what the binding is handed, and
the caller hands what it gave back to `read`, and
what it threw to `failed`.

`Infer` is the port a host is asked through, which an adapter of its
binding carries out, so the code that asks is written once for every
host.

What is here:

- `Api`, a `Provider`'s API at its base, with the key its requests
  carry, each provider's own way, as a `Secret`,
  and the `Limits` its answers are read within, or a model Workers AI
  or Spin runs, with neither base nor key. A model is never a default,
  and neither is a chat server's or Bedrock's base.
- `Ask`, what a model is asked: the model's id, the instructions, the
  `Message`s, which carry texts and `Image`s, the `Schema`, the most
  tokens, and a temperature where the caller sets one.
- `Schema`, a JSON Schema within the subset every provider holds an
  answer to in its strict mode, refused by its place and keyword where
  it is not, and the check of an answer against it.
- `Answer`, the JSON value the model wrote, which meets the schema,
  with the `Usage` the provider counted, its word for why the model
  stopped, and the model it says answered.
- `Questions`, what a decision model is asked: a state and named
  `Question`s, each a yes-or-no question, a choice, a score or a box
  to find in an image, which `Api::decide` asks of `TypeSafe`'s System
  One API and whose `Decision` holds a `Judgement` of each, with
  the probability of every option.
- `InferError`, whose `Kind` tells a refused key, a rate limit with the
  wait the provider asked for, a spent budget, an overloaded provider, a
  prompt longer than the model's context, a refusal by the model or its
  safety layer, an answer cut off, an answer that is not JSON or does
  not meet the schema, and a failure on the provider's side apart.

Each provider holds the answer to the schema its own way:

| Provider | How |
|---|---|
| Anthropic | `output_config.format` |
| `OpenAI`'s Responses API | `text.format` |
| A chat-completions server | `response_format`, or by telling the model the schema where it holds none (`ChatFormat`) |
| Gemini | `responseJsonSchema` |
| Bedrock's Converse API | `outputConfig.textFormat` |
| Workers AI | `response_format`, the schema alone in it as its JSON Mode writes it (`ChatFormat`) |
| Spin | not at all: its model is told the schema in the prompt |

None needs a stream to do so, so none is read as one. Whatever the
provider promises, every answer is checked against the schema here, so a
server that holds it less strictly is held to it all the same.

An answer is read within bounds: its bytes, how deep its JSON nests, the
provider's and the model's alike, and how much of what was said an
error quotes, which is withheld as another system's words are, since a
provider or a model may repeat the prompt. Prompts, batching and what
the answer means stay with the caller.

A Bedrock request without a key is signed by its caller, with
`lunarlight_aws`, for the service `BEDROCK_SERVICE`; this crate reads
no clock and holds no AWS keys.

With the `problem` feature, which is off by default, an `InferError`
explains itself as a `lunarlight_problem::Problem`.

The answers are shared with any other implementation in `vectors/llm/`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
