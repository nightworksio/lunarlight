# Apps in the browser

An app that runs in a browser is one page and the files it loads. Here is
what serves it.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`spa`](#spa) | a built single-page app, served from memory | yes | | |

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

A build can write a `List` of its files, and `Spa::of` makes the app of it.
See the [crate README](../../crates/lunarlight-spa/README.md),
[the spec](../spec/l2-app.md) and [`vectors/spa`](../../vectors/spa).
