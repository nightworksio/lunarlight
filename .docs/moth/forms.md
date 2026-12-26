# Forms and uploads

What a page posts: a form's fields read into a type of yours, and a form
in parts, with its files. The crate is
[`lunarlight-moth`](../../crates/lunarlight-moth/README.md), and the
readers are [`lunarlight-http`](../../crates/lunarlight-http/README.md)'s.

## A form's fields

`Form<T>` reads a body whose one `Content-Type` is
`application/x-www-form-urlencoded` into your type:

<!-- from: crates/lunarlight-moth/src/form.rs -->

```rust
#[derive(Deserialize)]
struct SignUp {
    name: String,
    age: Option<u8>,
    #[serde(default)]
    news: bool,
}

async fn sign_up(Form(sent): Form<SignUp>) -> String {
    format!("{} {:?} {}", sent.name, sent.age, sent.news)
}

let app = App::new(()).post("/sign-up", sign_up)?;
let request = http::Request::post("/sign-up")
    .header("content-type", "application/x-www-form-urlencoded")
    .body(b"name=Ada+L&age=&news=on".to_vec())?;
```

How a value is read:

| Your field | Read from |
|---|---|
| a text | the value as it is, `+` a space and each escape decoded |
| a number | its digits; `NaN` and the infinities are refused |
| a `bool` | `true`, `false`, or the `on` a ticked checkbox sends |
| an enum | a variant that holds nothing, by its name |
| an `Option` | none where the field is not sent, or is sent empty |
| a `Vec` | every value of the name, in order |

A name given twice where one value is read is refused: which one is
meant cannot be told. A field your type does not name is passed over.

The form is read strictly. A `%` that starts no escape, or bytes that
are no UTF-8, refuse the body, so a value is never read two ways. It is
read within the reader's own bounds, a mebibyte and a thousand fields.

## A form in parts

`Multipart` reads a body whose one `Content-Type` is
`multipart/form-data`, between the lines of the boundary that header
names. Each part is a field's value or a file:

<!-- from: crates/lunarlight-moth/src/form.rs -->

```rust
async fn upload(Multipart(form): Multipart) -> Result<String, Refusal> {
    let Ok(Some(file)) = form.get("file") else {
        return Err(Refusal::Missing { name: "file".to_owned() });
    };
    Ok(format!("{:?}: {} bytes", file.safe_name(), file.content().len()))
}
```

A part gives its `name()`, its `file_name()`, its `content_type()`, its
`headers()` and its `content()`. `get` refuses a name more than one part
has, and `all` reads each of them.

### A file's name is a stranger's

A file name is text the sender wrote. It may hold `../`, a `\`, a NUL or
a line break, and it names no place to store anything.

- Store a file under a name of your own, an id.
- Where you keep the sender's name, take `safe_name()`. It answers the
  name whole where it can be one segment of a path, and nothing
  otherwise. Nothing is taken out of a name to make it safe.
- A part's `content_type()` is the sender's word alone for what the
  bytes are.
- Serve what a stranger sent as [an attachment](files.md#read-a-file), so that
  no browser runs it.

The `filename*` of RFC 8187 is not read: RFC 7578 says a form must not
send it, and a part that has it is refused.

### Its limits

A form in parts is read whole, under the application's body limit, which
is a mebibyte unless you raise it. An application that takes files sets
both:

<!-- from: crates/lunarlight-moth/src/pipeline/tests.rs -->

```rust
let own = MultipartLimits::new().parts(2);
let limits = Limits::new().multipart(own);
```

| Limit | Its own default | Refused as |
|---|---|---|
| the body's bytes | 32 MiB, under the body limit | `too_long` |
| the parts | 1000 | `too_many` |
| one part's headers | 8 KiB | `header_too_long` |
| one part's content | 32 MiB | `part_too_long` |
| a part's name | 256 bytes | `name_too_long` |

## What is refused

| The request | Kind | Status |
|---|---|---|
| says its body is another type, or says so twice | `media` | 415 |
| is no form: an escape that is none, or no UTF-8 | `form` | 400 |
| is a form past its bounds | `form` | 413 or 400 |
| has fields that are not your type | `form_unfit` | 422 |
| names no one boundary | `multipart` | 400 |
| is not written as RFC 7578 writes one | `multipart` | 400 |
| is past a bound of its bytes or a part's | `multipart` | 413 |

A `form_unfit` names the field where your type names it, and never what
a value holds: it may be a password. A `multipart` says the reader's
kind, the byte of the body and the part.

Each is a `FeatureRefusal`, so `App::codes` names a code for it by its
value, a `FormRefused` or a `MultipartRefused`.

The specification is [moth-requests.md](../spec/moth-requests.md#forms).
