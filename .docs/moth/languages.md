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
    language.say(&Sentence::plain("acme.hello", "Hello")).text
}
let app = App::new(()).readers(languages).get("/", hello)?;
```

`Catalogs` takes your catalog and those of the crates whose refusals your
visitors read. `lunarlight_moth::CATALOGS` is every one the core says a
refusal by, and `lunarlight_moth_auth::CATALOGS` every one of its sign-in.
`lunarlight-moth-contract`, `lunarlight-moth-files` and
`lunarlight-moth-webhook` have a `MESSAGES` each, and so has
`lunarlight-audit`, whose errors a handler may answer with.

A catalog added later words a message of an earlier one anew, under the same
id.

A message whose reason is in no catalog you added is told in English whole, so
leave none of them out.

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

`language.say(&sentence)` answers the text with the language it is in, which
is the page's `lang`: a sentence that is not in the reader's language is told
in the nearest that has it. `header()` of what it answers is the page's
`Content-Language`. The `Vary` is written for you.

Say the sentences of one page by `language.together([&title, &body])`, so that
all of them are in one language.

A text `say` answers is a text: escape it as you escape any other.

An entity tag of your own is another in each language. `language.etag("\"v7\"")`
is `"v7-nl"`, for a `File` or a `Cached`. With one tag for two languages a
cache may take a `304` for the Dutch page as leave to show the English one.

## A problem of your own

Give each code the id of its title, by `title_id` after its `title` in
`codes!`, and the id of its docs by `docs_id` after its `docs`, which the
error index publishes. Make the problem by `Problem::saying`.

A problem is told with its title and with the problems that led to it, or in
English whole. `Content-Language` is left out where a title has no id, since
the document is then in two languages. The place of a remedy is the same in
every language.

## A page for a refusal

`App::refusals` hands your function who reads the answer beside the refusal,
so a page for a `404` is told in their language too: `Refusal::sentence` is
the message, and `lunarlight_moth::told` its text with the language it is
in.

## A mail

A mail to whoever sent the request is said by their `Language`, before you hand
it to your mailer.

One to anybody else, an invitation or a share, is not: the sender's language is
not its reader's. Render it by the `Catalogs`, in the language you keep of
whoever it is for, as a job does.

The notices of sign-in take a language along, since they are sent after the
request was answered: the one you keep of the person. A link they asked for is
in the one you tell the outbox, `outbox.read_in(language.tag())`, where you keep
none. [Sign-in](sign-in.md#in-whose-language) has the rest.

A job has no reader either. Keep the `Catalogs` you make, and say a message by
`catalogs.render(&sentence.said(), &tag)`, in the language you keep of whoever
the job is about.
