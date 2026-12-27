# Lunarlight — specification, the language of a request's reader

Part of [Moth's specification](moth.md), which says what an application is
made of; this part says how each of its answers is in the language of whoever
reads it.

What a language tag is and how one is chosen are [`locale`](l1.md)'s, and the
messages and what puts one into a language [`catalog`](l2-text.md)'s, both
components of the kit. `moth-locale` joins them to an application.

- **What an application has.** `Languages` is made of the application's first
  language and its `Catalogs`, and each other language it offers is named by
  `and`. A catalog that has a language does not offer it.
- **Where a request says it.** Each `Source` is asked in the order the
  application names them, and there is none it did not name: the first part of
  the path, a cookie, and `Accept-Language` by RFC 4647's lookup. A path and a
  cookie hold the tag of a language offered, in any case, and nothing else.
  The first that names one settles it; else the first language stands.
- **When.** `App::readers` asks once, before the request is routed or held to
  a guard, so whatever refuses it is told in that language too.
- **A handler** takes a `Language`: its tag, its direction, and `say`, which
  puts a `Sentence` into it and names the language it is then in. `together`
  puts several into one. An application whose handler takes one and that
  has no `Languages` does not start.
- **A refusal and a problem** made of messages are
  [told](moth-requests.md#the-language-of-an-answer) by the pipeline.
- **Caches.** An answer that was written by the language names in its `Vary`
  the headers that were asked to find it, and none where the path settled it.
- **Entity tags.** A page of several languages has a tag for each, which
  `Language::etag` makes of the one the application has.
- **A mail** to whoever sent the request is worded by the same `say`, and one
  to anybody else as a job words one. A notice of `signin`'s takes a language
  along ([sign-in](l3-signin.md)).
- **A job** has no reader. It renders a message by the `Catalogs` in the
  language the application keeps of whoever it is about.

A log line is in English, whoever asked.
