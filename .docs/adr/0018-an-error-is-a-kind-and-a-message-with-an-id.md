# ADR-0018: An error is a kind and a message with an id, and quotes no system's words unwithheld

**Status:** Accepted
**Date:** 2027-01-01

## Context

Each component fails in its own ways, and an application uses a dozen of
them. It matches on a failure, logs it, shows it to a person who may read
Dutch, and answers it as a problem to whoever called.

An error written as a sentence serves the log alone. Nobody after it can tell
the sentence from the values in it, so it cannot be put into another language,
and a match on it breaks when a word changes.

A client's error has a second danger. What failed is another system, which
repeats the request it refused, and a request carries a credential. AGENTS.md's
rule 3 says nothing can print a secret.

[ADR-0008](0008-a-readers-error-is-a-kind-and-a-place.md) settles the errors of
a reader. This is what every error shares.

## Decision

1. **Every public error answers `kind()`,** the `snake_case` word a vector
   expects and every language shares. An error whose reasons form an enum
   answers it from `reason()`, and that enum, named `…Kind`, answers `name()`.
   Each is `#[non_exhaustive]` but where its cases are all there can be.

2. **What an error says is a message of its crate's catalog:** an id with its
   arguments, each marked public or private, beside the English
   (`lunarlight-said`). `said()` answers the id and the arguments, and
   `Display` the English. Whoever shows it chooses the language last.

3. **Another system's words are held in a `Quoted`,** which
   `lunarlight-withheld` can only make by withholding every credential in them.
   No error holds such words as a text, and no error's code withholds by
   itself.

4. **What a service answered is read by one name in every client:**
   `retry_after()` is the wait it asked for and `said()` what it said, held
   with the status and the service's code in one `http::ServiceAnswer`.

5. **An error converts into a `Problem` behind a feature,** off by default, so
   no component forces the error model on its user (ADR-0001, decision 4).

6. **The shape is held by a test.** `lunarlight-arch` fails on a public
   error without `kind()`, a quote withheld by hand, a wait under another name
   and an error no problem is made of.

## Alternatives

**One error type for the kit.** A caller would match once. It lost because
every component would depend on it, which ADR-0001 refuses, and because its
cases would be the sum of every component's, so that a match on one reader's
failure names forty others.

**A boxed error or `anyhow`.** It is the least to write. It lost because a
caller cannot match on what is in the box, and another language has no such
value to hand it.

**The sentence in the error, and translations looked up by the English.** Most
translation tools work so. It lost because rewording the English loses every
translation, and because two sentences alike in English may differ in the next
language.

**A redactor over the log, and the words as they came in the error.** It lost
because an error also reaches a screen, a notification and an error tracker,
and each of those would have to remember the redactor. A type that withholds as
it is made cannot be forgotten.

## Consequences

**A crate that says anything has a catalog,** `messages/en.toml` with each
translation beside it, and functions written from it.

**An operator loses a word now and then.** The withholder guesses over somebody
else's sentence, and takes out what only looks like a credential.

**A new client starts from `ServiceAnswer`,** so a caller's retry reads every
service alike.

## Related

- [ADR-0008](0008-a-readers-error-is-a-kind-and-a-place.md): a reader's errors,
  which hold no part of the text at all
- [ADR-0003](0003-one-answer-in-three-languages.md): an expected failure is a kind
- SPEC 2.1, principles 4 and 5
