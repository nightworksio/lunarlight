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
async fn report(ranged: Ranged) -> Result<File, FileError> {
    let file = File::new(b"0123456789".to_vec()).media("text/plain")?;
    Ok(file.attachment("r\u{e9}sum\u{e9}.txt")?.ranged(ranged))
}

let app = App::new(()).get("/report", report)?;
let request = http::Request::get("/report").header("range", "bytes=2-4").body(Vec::new())?;
let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
    return Err("the handler answers at once".into());
};
assert_eq!(response.status(), 206);
assert_eq!(response.body(), b"234");
assert_eq!(response.headers()["content-range"], "bytes 2-4/10");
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

### One range of it

A handler that takes `Ranged` and hands it to `File::ranged` answers a
`GET` for one range:

| The request | The answer |
|---|---|
| one range within the file | `206`, the part, a `Content-Range` |
| one range past its end | `416`, `Content-Range: bytes */length` |
| no range, several, or one that cannot be read | `200`, the whole |
| an `If-Range` | `200`, the whole |
| any method but `GET` | `200`, the whole |

A file carries no validator an `If-Range` could be compared with, so
such a request is answered the whole, as RFC 9110 has it. The bytes are
held whole in memory: a response has its whole body, on every host.

The specification is [moth-requests.md](../spec/moth-requests.md#redirects-and-files).
