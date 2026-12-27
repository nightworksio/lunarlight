# The reader's language

[`lunarlight-moth-locale`](../../crates/lunarlight-moth-locale/README.md)
finds the language of whoever sends a request, hands it to your handlers, and
tells each refusal and each problem in it.

## Your messages

Keep each text a person reads in a catalog, one file for each language, as
[the guide to messages](../guides/messages.md) says. List the groups a
visitor reads under `sentences`: each is then a `Sentence`, which can hold no
private value.

## The languages

<!-- from: crates/lunarlight-moth-locale/src/lib.rs -->

```rust
// Its languages, the first for whoever asks for none of them.
let languages = Languages::new("en".parse()?, catalogs)
    .and("nl".parse()?)
    .by(Source::Choice("language".to_owned()))
    .by(Source::Header);

async fn hello(language: Language) -> String {
    language.say(&Sentence::plain("acme.hello", "Hello"))
}
let app = App::new(()).readers(languages).get("/", hello)?;
```

`Catalogs` takes your catalog and those of the crates whose refusals your
visitors read, `lunarlight_moth::MESSAGES` and
`lunarlight_moth_auth::MESSAGES`. A catalog added later words a message of an
earlier one anew, under the same id.

A draft is told in English until somebody has approved it.
`Catalogs::drafts` shows drafts, for whoever reads them over.

## Where it is asked

Name each source in the order you mean, and leave out what you do not want:

- `Source::Path` reads the first part of the path, `/nl/notes`. An address
  for each language is what a cache and a search engine read best.
- `Source::Choice` reads what a person chose, from the cookie you name. Setting it
  is yours.
- `Source::Header` reads `Accept-Language`, what the browser says.

## A page

`language.tag()` is the page's `lang` and `language.direction()` its `dir`.
Add `language.header()` to its headers, which is its `Content-Language`. The
`Vary` is written for you.

A text `say` answers is a text: escape it as you escape any other.

## A page for a refusal

`App::refusals` hands your function who reads the answer beside the refusal,
so a page for a `404` is told in their language too: `Refusal::sentence` is
the message, and `Reader::told` its text with the language it is in.

## A mail

Say its subject and its text before you hand it to your mailer. The notices of
sign-in are sent after the request that led to them was answered, and are
worded in one language.
