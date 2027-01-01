# lunarlight-moth-webhook

Moth's webhooks, both halves of them: those an application sends, held
in its context for the handlers that write them and sent from a
scheduled job, and those it is sent, each verified before its handler
runs.

The webhooks it sends are a component, `lunarlight-webhook-sender`, and
the scheme of each vendor whose deliveries it verifies another,
`lunarlight-webhook`; a program takes either with no crate of Moth. An
application names them for what they do, and this crate for joining them.

What is here:

- `AppWebhooks`, through which an application runs the webhooks its
  context holds, `app.run_webhooks::<Hooks>(schedule)`: their tables are
  made as it starts, and what is due is sent from the job `JOB`.
- `Sending`, the webhooks as a handler takes them, to write one with the
  data it tells of. It says what it needs in its wiring: an application
  that has a handler write webhooks and runs none does not start.
- `Sends`, what the webhooks are to the job:
  `Webhooks` over any ports, with
  `DynSends` for the application that chooses them as it starts.
- `app.webhook(template, hook, handler)`, a route whose request a
  `Webhook` verifies by its vendor's scheme before its handler runs,
  which takes what was proven as a `Delivery`, with a replay refused
  where the hook remembers what it verified. A delivery that fails is
  answered as `Unverified`, in the words of `MESSAGES`.

## Hosts

A host with a SQL database and scheduled jobs sends them: natively, on
Cloudflare Workers over D1, on Spin and on AWS Lambda. Fastly Compute has
neither, and refuses to start an application that has the job. Every
host verifies the webhooks an application is sent.

A feature crate is a part an application may leave out, so it names no
other feature crate, builds for both wasm32 targets, and reaches no
runtime. This one names Moth's core, the engines, and the ports they are
made of. Its row in the architecture table lists `http` alone.

With the `problem` feature, on by default as Moth's core has it, an
`Unverified` and each error of the engine explain themselves as a
`lunarlight_problem::Problem` under the application's code.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
open source under the [MIT licence](../../LICENSE-MIT) or the
[Apache License 2.0](../../LICENSE-APACHE), as you choose.
