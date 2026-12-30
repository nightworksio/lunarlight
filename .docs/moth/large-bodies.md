# Large bodies

A request's body is read whole before your handler runs, and an answer is
held whole before it is sent. That is right for a form or a JSON document,
and wrong for a video or an export of a million lines. A handler that takes
a `BodyStream` or an `AnswerStream` works a piece at a time instead.

## Read a body

`BodyStream` is an extractor. Ask it for each piece until it has none:

<!-- from: crates/lunarlight-moth/src/conformance.rs -->

```rust
/// How many bytes its body has, none of them kept.
async fn measured(mut body: BodyStream) -> Result<String, BodyFault> {
    while body.piece().await?.is_some() {}
    Ok(format!("{} bytes", body.read()))
}
```

- The handler runs once the request's head is there. A guard, a rate limit or
  an admission that refuses the request costs none of its body.
- The next piece is read when you ask for it, so your client waits for you.
- A body that is too long, too late, broken off or not as long as it said is
  a `BodyFault`. With `?` the request is answered `413`, `408` or `400`.
- Keep nothing you read where it is used until the body has ended: half of it
  may be all there is.

## Write an answer

`AnswerStream` makes `Pieces`, whose writer runs while they are sent:

<!-- from: crates/lunarlight-moth/src/conformance.rs -->

```rust
/// One to three, a line each.
async fn numbers(answer: AnswerStream) -> Pieces {
    let numbers = answer.produced(1, |mut writer| async move {
        for number in 1..=3 {
            writer.send(format!("{number}\n")).await?;
        }
        writer.end()
    });
    numbers.media(HeaderValue::from_static("text/plain; charset=utf-8"))
}
```

- `produced(capacity, work)` runs your work beside the answer. It waits while
  `capacity` pieces are unread, so a slow client holds few of them.
- `sized(capacity, length, work)` says the length first, so a client can show
  how far it is.
- `channel(capacity)` hands you the writer to keep elsewhere.
- Finish with `writer.end()`. Without it the answer breaks off and its client
  sees that, so an error halfway never looks like a whole file.

The head is sent before the first piece, so check what may be refused before
you make the answer.

## Answer from memory

A file you keep in memory is answered from where it is kept.
`answer.whole(piece)` sends one `Piece` and says its length. A
`Piece::shared(bytes, range)` shares an `Arc<[u8]>`, so no request copies it.

Take `Option<AnswerStream>` to serve on every host. It is `Some` where the
host sends an answer as it is written. It is `None` on AWS Lambda and on a
route whose answer is kept for an `Idempotency-Key`, so answer whole there.
`lunarlight-moth-spa` serves a built app's files this way.

## The bounds

Each way has a most and a time: 64 MiB in five minutes unless you say.

<!-- from: crates/lunarlight-moth-tokio/tests/server.rs -->

```rust
let bounds = StreamBounds::new(4, Duration::from_secs(5));
let app = App::new(()).limits(Limits::new().writing(bounds));
```

`Limits::reading` sets those of the bodies you read, and `body.at_most(n)`
holds one body to less.

A client that reads nothing of your answer is let go of at that time as well.
On Fastly the [platform](../spec/moth-hosts.md#what-streams-a-body) ends it.

## What does not go with it

An application does not start where a route takes its body in pieces and also
something that needs it whole: `Json`, a form, `Text`, a webhook, an
`Idempotency-Key` or the CSRF field of `SameOrigin`. The error names the route
and both.

An upload by someone signed in takes `SameOriginHeader` in place of
`SameOrigin`. It checks what the browser says of where the request came from,
and else a token in the `x-csrf-token` header, before a byte of the body is
read.

It does not start on AWS Lambda either, which hands a request over whole.
Every [other host](../spec/moth-hosts.md#what-streams-a-body) streams.

An answer in pieces is not packed for you: write the bytes of
`lunarlight-gzip`'s `Packer` and add a `Content-Encoding`.

## Test it

`TestHost` hands a body over in pieces of 1 KiB and reads an answer to its
end. `TestAnswer::broke_off` says why one stopped before that.

The specification is
[moth-requests.md](../spec/moth-requests.md#a-body-that-goes-by-in-pieces).
