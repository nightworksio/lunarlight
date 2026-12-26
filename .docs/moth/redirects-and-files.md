# Redirects and files

Two answers a page needs: sending a browser on, and handing it a file.
The crate is
[`lunarlight-moth`](../../crates/lunarlight-moth/README.md).

## A redirect

`Redirect` answers a `303` with a `Location`. Its place is checked as
the redirect is made, so a place nobody checked is never sent:

<!-- from: crates/lunarlight-moth/src/redirect.rs -->

```rust
let saved = Redirect::to("/notes/7?saved=1")?;
assert_eq!((saved.status().as_u16(), saved.location()), (303, "/notes/7?saved=1"));
assert_eq!(Redirect::to("/new")?.permanent().status().as_u16(), 308);

// A path is on this origin, and what a browser would read as another is none.
assert_eq!(Redirect::to("//evil.example"), Err(RedirectError::Authority));
assert_eq!(Redirect::to("/\\evil.example"), Err(RedirectError::Character { at: 1 }));
assert_eq!(Redirect::to("https://evil.example/"), Err(RedirectError::Relative));

// A URL is at an origin the application listed.
let listed = Destinations::listed(["https://id.example"])?;
assert!(Redirect::away("https://id.example/sign-in", &listed).is_ok());
assert_eq!(
    Redirect::away("https://evil.example/", &listed),
    Err(RedirectError::Unlisted)
);
```

| Status | Named | The browser then |
|---|---|---|
| 303 | the default | fetches the place with a `GET`: what follows a posted form |
| 302 | `found()` | as a `303`, for a client that knows no other |
| 307 | `temporary()` | sends the request again as it was, this once |
| 308 | `permanent()` | sends the request again as it was, from now on |

### Where it may lead

An application that redirects to whatever a `next` in its query names
sends its users wherever a link's writer likes. So:

- `Redirect::to` takes a path of your own: it starts with one `/`.
- `Redirect::away` takes an `http` or `https` URL at an origin your
  `Destinations` list. Keep the list in your context.

| The place | Refused as |
|---|---|
| holds a `\`, a space, a control character or a character past ASCII | `character` |
| does not start with a `/` | `relative` |
| starts with `//`, which a browser reads as a host | `authority` |
| carries a login | `login` |
| is no `http` or `https` URL every reader reads alike | `url` |
| is at an origin that is not listed | `unlisted` |

A handler may return the error as it is. It answers a `400` of the kind
`redirect`, as the request asked for a place the application does not
send to.

## A file

`File` answers bytes with their type, their length and
`X-Content-Type-Options: nosniff`, so a browser does not read a stored
upload as a page:

<!-- from: crates/lunarlight-moth/src/file.rs -->

```rust
async fn report(asked: FileAsked) -> Result<File, FileError> {
    let file = File::new(b"0123456789".to_vec()).media("text/plain")?;
    Ok(file.attachment("r\u{e9}sum\u{e9}.txt")?.etag("\"v7\"")?.asked(asked))
}

let app = App::new(()).get("/report", report)?;
let request = http::Request::get("/report").header("range", "bytes=2-4").body(Vec::new())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("the handler answers at once".into());
};
assert_eq!(response.status(), 206);
assert_eq!(response.body(), b"234");
assert_eq!(response.headers()["content-range"], "bytes 2-4/10");
assert_eq!(response.headers()["etag"], "\"v7\"");
assert_eq!(
    response.headers()["content-disposition"],
    "attachment; filename=\"r_sum_.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9.txt"
);
```

- `media` says what the bytes are. Without it they are
  `application/octet-stream`.
- `attachment` has the browser save the file under a name, and `inline`
  show it.
- The name is written twice: a `filename*` in UTF-8, as RFC 8187 encodes
  it, and a `filename` of ASCII for a client that reads no other.
- A name is one segment of a path, or the file is not named.

### Its version

`etag` gives the file an entity tag, `"v7"` or the weak `W/"v7"`, and
`modified` the time it was last changed. It answers them as `ETag` and
`Last-Modified`.

A handler that takes `FileAsked` and hands it to `File::asked` answers
what a `GET` or a `HEAD` asks of them, the first of these that holds:

| The request | The answer |
|---|---|
| an `If-Match`, no strong tag of which is the file's | `412` |
| no `If-Match`, an `If-Unmodified-Since` before its last change | `412` |
| an `If-None-Match`, a tag of which is the file's | `304` |
| no `If-None-Match`, an `If-Modified-Since` at or after its last change | `304` |
| anything else | the file |

- A `304` has no body. It carries the `ETag`, or the `Last-Modified` of
  a file that has no tag.
- A `*` names any version, so it holds for every file.
- A condition that cannot be read is passed over.
- A request of another method is not weighed: a handler that changes
  something weighs its own conditions, with `precondition`.

`kept` says how long the file is kept, and by whom.

### A file too large to be held

`File::new` holds the bytes. `File::written` is handed how long the file is, and
a function that writes it as it is sent:

<!-- from: crates/lunarlight-moth/src/file/written.rs -->

```rust
async fn zeros(answer: AnswerStream, asked: FileAsked) -> File<Written> {
    let file = File::written(answer, 1 << 20, |_, mut writer| async move {
        while let Some(left @ 1..) = writer.left() {
            writer.send(vec![0; usize::try_from(left).unwrap_or(4096).min(4096)]).await?;
        }
        writer.end()
    });
    file.asked(asked)
}
```

The function is handed the first byte that was asked for, and
`PieceWriter::left` says how many are still to write. Everything above holds for
it alike, a range among it.

- A file, or a part, longer than [`Limits::writing`](large-bodies.md#the-bounds)
  is refused before its head is sent. A client reads it a part at a time.
- A function that ends before it wrote them all breaks the answer off.

### Any other answer

`Cached` does the same for whatever a handler answers. Here the tag is
made of the body:

<!-- from: crates/lunarlight-moth/src/cached.rs -->

```rust
async fn rates(asked: Conditions) -> Result<Cached<&'static str>, Refusal> {
    let minutes = CacheDirective::MaxAge(Duration::from_mins(5));
    let kept = CacheControl::new([CacheDirective::Public, minutes])?;
    Ok(Cached::new("1 EUR is 1.08 USD", kept).etag_of_body().asked(asked))
}
```

An answer to someone who signed in is `private, no-store` unless you say
how it is kept, and one that sets a cookie is never kept by a cache that
several clients share.

### An answer that is packed

A long answer of text or JSON is packed with gzip for a client that takes
it. You do nothing for it, and nothing that could hold a secret is packed:
its length would tell a stranger whether a guess is right.

So an answer to a request with a cookie, a token or a session is sent as it
is. Say otherwise where you know what it holds:

<!-- from: crates/lunarlight-moth/src/packed.rs -->

```rust
/// The same table for everyone, asked for with a session's cookie.
async fn rates() -> Packed<String> {
    Packed::holding_no_secret("1 EUR is 1.08 USD\n".repeat(100))
}
```

- An answer kept as `public` is packed whoever asks, as you said that a
  cache may give it to anyone.
- `Packed::never` leaves one plain: one that holds a secret though nobody
  signed in, or whose tag a client sends back in an `If-Match`.
- `App::compression` changes the least length, 1024 bytes, and
  `App::without(Stage::Compression)` packs nothing.

On Workers the edge packs instead, by its own rules.
[The specification](../spec/moth-requests.md#an-answer-that-is-packed) lists
what is packed and what is not.

### One range of it

The same `FileAsked` answers a `GET` for one range:

| The request | The answer |
|---|---|
| one range within the file | `206`, the part, a `Content-Range` |
| one range past its end | `416`, `Content-Range: bytes */length` |
| no range, several, or one that cannot be read | `200`, the whole |
| an `If-Range` that does not name the file | `200`, the whole |
| any method but `GET` | `200`, the whole |

An `If-Range` names the file by a strong tag that is the file's. Only a file
with no tag is named by the very second it was last changed at, as two versions
may be of one second. A weak tag names no bytes, so it never does.

The bytes of a `File` are held whole in memory. An answer too large for that
is [written piece by piece](large-bodies.md).

The specification is [moth-requests.md](../spec/moth-requests.md#redirects-and-files).
