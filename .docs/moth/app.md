# An app in the browser

[`lunarlight-moth-spa`](../../crates/lunarlight-moth-spa/README.md) serves a
built single-page app beside your routes. The app itself is
[`spa`](../components/apps.md#spa)'s.

<!-- from: crates/lunarlight-moth-spa/src/lib.rs -->

```rust
let page = r#"<!doctype html><script type="module" src="/app-3f9c2a1b.js"></script>"#;
let site = Spa::new(Page::new(page.as_bytes()))
    .asset(Asset::hashed("/app-3f9c2a1b.js", "text/javascript", &b"start()"[..]))
    .path("/")
    .path("/notes/{id}")
    .site()?;
let app = App::new(())
    .get("/api/notes", || async { "the notes" })?
    .spa(site)?;
```

Name every path your app routes in the browser with `path`. Any other address
is a `404`, as a problem, and so is a script of an earlier build.

Keep your API under a prefix of its own, such as `/api`. A route written as a
path of the app is refused when the application is built.

## Its policy

The page may load its own files and run its own scripts, and nothing else. An
inline script in the page runs because its hash is in the policy, so you write
no nonce.

A page that loads a script, a style or an icon from another site, or from a
`data:` address, is refused until you name the source:

<!-- from: crates/lunarlight-spa/src/spa.rs -->

```rust
let site = app()
    .outside(Directive::ImgSrc, Source::Data)
    .outside(Directive::ScriptSrc, Source::Host(HostName::new("cdn.example")?))
    .site()?;
```

An app whose scripts ask another origin adds it to the policy:

<!-- from: crates/lunarlight-spa/src/spa.rs -->

```rust
.security_headers(move |policy| {
    let asked = [Source::SelfOnly, Source::Host(api)];
    SecurityHeaders::strict().csp(policy.set(Directive::ConnectSrc, asked))
})
```

## Where the files come from

Embed them in the program, or read them when the host starts.
[`lunarlight-bundle`](../components/apps.md#from-a-crate-to-its-files) builds
them from a crate and writes a `List`, which spares you naming each: `Spa::of`
takes the list and a function from a file's name to its bytes.

On Workers, a CDN or a file server of your platform, give the platform the
files with a hash in their name and keep the page in the application.
[The spec](../spec/moth-app.md#hosts) says how the two stand together on each
host.
