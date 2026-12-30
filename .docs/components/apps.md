---
goal: Ship a browser app
---

# Apps in the browser

An app that runs in a browser is one page and the files it loads. Here is
what serves it, what its page asks the API through, and the contract that
API is held to.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`spa`](#spa) | a built single-page app, served from memory | yes | | |
| [`client`](#client) | what its page asks the API, typed | yes | | |
| [`contract`](#contract) | the API's routes as OpenAPI, a check against the last release, and clients | yes | | |

[Moth](../moth/README.md) joins it to an application, and it works without.

## `spa`

You hand over the page and its files, and say which paths are the app's own:

<!-- from: crates/lunarlight-spa/src/spa.rs -->

```rust
let page = r#"<!doctype html><script type="module" src="/app-3f9c2a1b.js"></script>"#;
let site = Spa::new(Page::new(page.as_bytes()))
    .asset(Asset::hashed("/app-3f9c2a1b.js", "text/javascript", &b"start()"[..]))
    .path("/")
    .path("/notes/{id}")
    .site()?;
```

`site.answer(method, path, &headers)` then gives the status, the headers and
the bytes, from any server.

- A file with a hash in its name is kept for a year. The page is asked for
  again each time, and costs a `304` where it has not changed.
- Brotli and gzip are made by your build and handed over with
  `Asset::packed`. Nothing is packed while someone waits.
- A path that is none of yours is not answered with the page, so a misspelt
  API address is a `404`.
- The page gets a Content-Security-Policy made for it: its own files, its own
  inline scripts by their hashes, and its own WebAssembly. Nothing else runs.

What is wrong is found by `site()`, before anyone opens the page: a script the
page names and you did not give, two files at one path, an `onclick` or
another site's script the policy would stop. Name such a site with `outside`
where you mean it.

### From a crate to its files

`lunarlight-bundle` builds a crate for the browser and writes the files:

```sh
lunarlight-bundle --package notes-page --name notes \
  --page web/index.html --asset web/style.css --file web/robots.txt \
  --budget 300000 --out dist
```

Write your page with plain names, `/style.css` and `/notes.js`. The command
puts each file's hash in its name and writes that name into the page. It packs
each file, and fails where the module is larger than your budget or the page
names a file you did not give.

`<script type="module" src="/notes.js"></script>` is all that starts the app,
so it needs no inline script and no nonce. A page that does more has a script of
its own, given with `--asset`, which imports from `/notes.js`.

`--under /assets/` serves the scripts and the module below that path. With
`--bin page` the app is a binary of the crate, whose `main` runs, and not its
library.

It writes a `List` of the files, and `files.rs`, which embeds them. `Spa::of`
makes the app of the two:

<!-- not run: `files` is the module your own build writes -->

```rust
#[path = "../dist/files.rs"]
mod files;

let site = Spa::of(&List::read(files::LIST)?, files::read)?
    .path("/")
    .path("/notes/{id}")
    .site()?;
```

Its [README](../../crates/lunarlight-bundle/README.md) says how it finds its
tools. Another build can write a `List` as well.
See the [crate README](../../crates/lunarlight-spa/README.md),
[the spec](../spec/l2-app.md) and [`vectors/spa`](../../vectors/spa).

## `client`

Your page asks in your own types, and learns why where there is no answer:

<!-- from: crates/lunarlight-client/src/lib.rs -->

```rust
let base = Base::new("https://notes.example", Plain::Refused)?;
let token = Credential::new(Secret::new("the page's token".to_owned()))?;
let client = Client::new(&http, base).csrf(token);

// A save that another came before is answered with what is there: an
// answer, as the question says so, and not a failure.
let mine = Note { text: "mine".to_owned(), version: 2 };
let save = Ask::put("/api/notes/7").json(&mine)?.reads::<Note>().or::<Note>(409);
let answer = answered(client.ask(save))??;
assert_eq!(answer, Either::Other(Note { text: "theirs".to_owned(), version: 3 }));
```

In a browser, `http` is
[`egress-fetch`](../../crates/lunarlight-egress-fetch/README.md)'s `page`: it
sends to the server the page came from, with its cookies, and gives a request
up by the two time limits you hand it. `page_origin` is the address.

An error has a `reason()` your page can act on:

| `Kind` | What happened | What the page does |
|---|---|---|
| `Ended` | the session ended | has the person sign in, and keeps what they wrote |
| `Refused` | the service said no | shows its `problem()`, each place beside its field |
| `Offline` | it was never sent | asks again once there is a network |
| `Unanswered` | it was sent, and nothing came back | reads what is there before it saves again |
| `Unreadable` | the answer is of another type | says so: page and server are not of one build |
| `Unsendable` | the question is written wrong | is mended |

`may_be_done()` says whether a change may have been made all the same: a
`504` is `Refused`, and the note may be saved.

Give up what nobody waits for any more:

<!-- from: crates/lunarlight-client/src/turns.rs -->

```rust
let searches = Newest::new();
let first = searches.ask(async { "the answer to `no`" });
let last = searches.ask(async { "the answer to `note`" });
assert_eq!(answered(first)?, None);
assert_eq!(answered(last)?, Some("the answer to `note`"));
```

`Visit` does the same for every question of a page, as the page is left. Both
abort the request under way.

See the [crate README](../../crates/lunarlight-client/README.md),
[the spec](../spec/l2-app.md) and [`vectors/client`](../../vectors/client).

## `contract`

Describe each route as an `Operation`, and the contract writes its `OpenAPI`
document, holds it to the one you released, and writes a client:

<!-- from: crates/lunarlight-contract/src/lib.rs -->

```rust
let contract = Contract::new()
    .with(Operation::get("show note", "/notes/{id}").answers::<Note>(200))?;

let openapi = contract.openapi("Notes", "1.0.0");
assert!(openapi.contains(r##""$ref": "#/components/schemas/Note""##));

let released = Contract::read(&openapi)?;
assert!(diff(&released, &contract).holds().is_ok());
assert!(diff(&released, &Contract::new()).holds().is_err());
```

- Keep the document you released, and let `diff` fail your build where a
  change would break a client written against it.
- `Client::new(language).files(&contract)` writes a client in Rust,
  TypeScript, PHP or Python, over a transport of yours.
- `Contract::read_any` reads a document of any writer, and lists each part
  a contract does not hold.

[Moth](../moth/contracts.md) describes each route of an application as it
is added. See the [crate README](../../crates/lunarlight-contract/README.md),
[the spec](../spec/l2-contract.md) and
[`vectors/contract`](../../vectors/contract).
