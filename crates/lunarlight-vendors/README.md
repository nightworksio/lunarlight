# lunarlight-vendors

Layer 1, values: what a vendor's own words for a refusal mean, the
same to every client of the vendor.

A service names why it refused in words of its own beside the status: Google
by the gRPC `status` and the `reason` of an error's details, or in its older
APIs by the `reason` of each of its `errors`.

One vendor answers several clients: Google is Gmail to `mail`, Cloud
Translation to `translate` and Gemini to `llm`. A client that read the words
alone could take `dailyLimitExceeded` for a rate limit, which a wait cures,
where another takes it for a quota spent, which a wait does not.

So a vendor's words are listed here once, each with its `Meaning`, and
each client maps a meaning to a kind of its own.

- `Meaning`: a quota spent, a credential refused, a rate limit reached, a
  service overloaded for now, or one that failed on its side.
- `google::meaning` reads Google's words: the gRPC status codes, the
  reasons of `ErrorInfo`, and the reasons of the `errors` its older APIs
  write. `google::WORDS` lists them.

`tables.json` holds every word with the name of its meaning, for the twins'
tests to read.

It names nothing: it reads a word, never a response, so the status and
the headers stay the client's to read.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
