//! Layer 2, engines: removing credentials from text, JSON values and streams.
//!
//! When every project writes its own scrubber, the rules differ slightly and
//! a fix in one never reaches the others. This is the one engine, with three
//! kinds of rule that work together in a [`Redactor`]:
//!
//! - **by key** ([`Keys`]): what is under `authorization` or `client_secret`
//!   goes whatever it looks like, in JSON, and in text as settings, queries,
//!   forms and logs write it. One set of keys serves both, so a document and
//!   the line it was logged on lose the same values, and [`Keys::holds`] says
//!   of a name alone whether it is one of them;
//! - **by shape** ([`Shape`]): text that only a credential is written as, so
//!   a token nobody registered is still caught, and an IBAN or a Dutch BSN
//!   whose [`Checksum`] holds. A secret in a URL's path, as a webhook's URL
//!   carries one, is a shape too: those of Slack, Discord and Telegram ship,
//!   with a key after a segment named for one, and
//!   [`Shape::segment_after`] names the segment after a prefix the caller
//!   knows;
//! - **by value** ([`Builder::known`]): the exact secrets this process holds,
//!   which need no shape at all, as they are written and as a URL, a form or
//!   a JSON string escapes them, by whichever encoder. With
//!   [`Builder::named_known`] each is written as `[REDACTED:NAME]`, by the
//!   name it was learned under, so a log says which secret was withheld
//!   without showing it.
//!
//! The three at work on a line, a JSON value and a stream:
//!
//! ```
//! use lunarlight_redact::Redactor;
//! use lunarlight_secret::Secret;
//! use serde_json::json;
//!
//! let redactor = Redactor::builder()
//!     .known(vec![Secret::named("DATABASE_PASSWORD", "hunter2")])
//!     .named_known(true)
//!     .build()?;
//!
//! // By value, under the name it was learned by, and by key.
//! let line = redactor.text("login failed for hunter2");
//! assert_eq!(line, "login failed for [REDACTED:DATABASE_PASSWORD]");
//! let line = redactor.text("GET /export?api_key=k-7f3a&page=2");
//! assert_eq!(line, "GET /export?api_key=[REDACTED]&page=2");
//!
//! let mut value = json!({ "user": "ada", "client_secret": "anything at all" });
//! redactor.value(&mut value)?;
//! assert_eq!(value, json!({ "user": "ada", "client_secret": "[REDACTED]" }));
//!
//! // A stream answers as `text` does, wherever its input is cut.
//! let mut stream = redactor.stream();
//! let mut written = stream.push(b"login failed for hun");
//! written.extend(stream.push(b"ter2\n"));
//! written.extend(stream.finish());
//! assert_eq!(written, b"login failed for [REDACTED:DATABASE_PASSWORD]\n");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It is tested in both directions, against what must be removed and against
//! ordinary lines that must be left alone, because a redactor that eats a
//! diagnosis is as broken as one that leaks.
//!
//! Four promises hold for every one of them:
//!
//! - **The rules read the text as it arrived.** What any rule matched is
//!   removed, and where matches overlap the whole of them becomes one marker.
//!   No rule's replacement hides the rest of a credential from another rule.
//! - **Redacting twice is redacting once.** A marker that is already in the
//!   text, or one that names a known value, is a wall no rule reads into or
//!   across. It ends no value that goes on past its line: what is beside it
//!   there, and on the lines after it, goes.
//! - **A [`Stream`] answers as [`Redactor::text`] does**, wherever its input
//!   was cut, and holds no more of it for a stranger's text than for any
//!   other. One answer differs: what eight readings leave goes with its whole
//!   line, and beside a known value that spans lines a stream takes out the
//!   side it is on alone.
//! - **Twice the text is twice the work**, whatever is in it. A log line is
//!   written by whoever sends the request.
//!
//! # Values over several lines
//!
//! A value of a credential's key is followed past its line, each line of it
//! removed on its own:
//!
//! - **a block**, `password: |` or `>`, with a tag, an anchor and a comment or
//!   none: every line further from the margin than the key;
//! - **a plain value that goes on**, as YAML, an INI file and a folded header
//!   write one, or that starts on the line below its key: as far as a block. A
//!   list below its key goes too, also where it is as far from the margin as
//!   the key. An entry of a mapping there (`name: a`) is no value;
//! - **a here-document**, `<<EOT`, `<<-EOT`, `<<~EOT` and PHP's `<<<EOT`, the
//!   word in quotes or not: up to the line that is the word, and for PHP begins
//!   with it. A word that is none by custom (`EOT`, `EOF`, `END_KEY`) may be a
//!   secret, so it goes, and everything after it. After a flag, or a name with
//!   no blank, `<<<word` hands the word over and begins no lines;
//! - **a string left open** at the end of its line, in `"`, `'`, three of
//!   either, or a backtick: up to the quote that closes it. An escaped quote
//!   closes none;
//! - **a line that ends in a backslash**, as a `.properties` file goes on: up to
//!   the next that does not.
//!
//! Where two readers of a text would not agree, as a shell, PHP and YAML do not
//! on `<<<word` or `&word`, the reading that withholds more is taken. Keys are
//! still looked for where the other reading has the value end: in `'one\' --token
//! 'two'` a shell has it end at the second quote, so both values go.
//!
//! **What is glued to a value goes with it**, as in `"abc"def`, `"a""b"` and
//! `[REDACTED]def`: up to the next blank, comma, semicolon or closing bracket, and
//! to `&`, `|`, `<`, `>` and an escape such as `\n`. A string that is glued goes
//! whole where it closes on the line. A string may have letters or a sign before
//! its quote, as `b"…"` and `$'…'` have.
//!
//! **What a command line hands over is read where it can only be read one way**:
//! after `<<<`, and after a flag such as `-p` or `--password`, that is a word with no
//! quote, backslash, backtick or `$(` in it, or one string that closes on its line
//! with none of those in it.
//!
//! Anything else is hidden to the end of its line, and on over each next one while
//! a quote is open or the line ends in a backslash. So `-p"a b" shown` keeps
//! `shown`, and `-pa\ b shown` does not.
//!
//! A setting whose value is such a command, `password=$(…)`, goes to the end of
//! its line too, and so does one whose value ends in the name of a key, which has
//! the next word for its own.
//!
//! A list or an object under such a key may go on over several lines too, as
//! `"tokens": [` with a value on each. Its lines go where they are further from the
//! margin than the key, and the bracket that closes it is left. An entry of a
//! mapping below a key is judged by its own name: `min_length: 12` below
//! `password:` is left, and `token: x` there is not.
//!
//! No count of lines or bytes ends one, and no marker does, since the rest of the
//! secret would be shown. **The price:** a value that never ends hides everything
//! after it. One stray `password: "` hides the text up to the next `"`, however
//! far that is. So a quote counts as open only where it starts the value of a
//! credential's key, and never elsewhere in prose.
//!
//! A stream carries the key, the margin and the quote or the word of such a value
//! from line to line, and nothing of the value.
//!
//! # What it does not do
//!
//! What it leaves:
//!
//! - a known value in a JSON number, or in another encoding. A secret that is
//!   also written as Base64 is handed over in that spelling too:
//!   [`spellings`] are the ways Base64 writes it;
//! - in text, an unquoted value of several plain words: `password: correct
//!   horse` reads as a sentence, and `password=correct horse` loses its first
//!   word alone. Under a key spelled as no word is, `DB_PASSWORD=correct
//!   horse` goes to the end of the line or the next `name=`. An
//!   `Authorization` header with a scheme nobody knows, one plain word, and
//!   more words after it reads as a sentence too;
//! - in text, what is on the next line of a list, an object or an element, but
//!   where it is further from the margin than a key that is the first on its
//!   line, and a key and its value that are fields of their own (`"name":
//!   "token", "value": …`). Hand JSON to [`Redactor::value`], which does the
//!   first;
//! - a value whose key has its `:` on the next line or a tag before it;
//! - the tail of an unquoted `key=value` after a quote, where a quote of its
//!   kind is before the key on its line, as a string the setting is in is;
//! - what follows a marker that is already there, past the next blank, but in a
//!   string and in a value over several lines, where it goes;
//! - what a string in code is put together with on the next line, `"one" +` and
//!   then `"two"`; the lines of a command in `$(` that closes on a later one,
//!   but for a here-document in it; and past its first blank, a string that is
//!   glued to a value and does not close on its line;
//! - a plain word after a flag where no other flag follows it, in a line that
//!   reads as prose: one with `the`, `use`, `flag` or `option` in it;
//! - a plain `name:password` after `-u` in a line without curl, whose `-u`
//!   alone takes one, and after `--user` in a line without a command that
//!   takes one so;
//! - a token of lower-case letters alone after `Bearer` or `Basic`, without its
//!   header;
//! - a JWT glued to a letter or a digit other than an escape such as `\n`,
//!   `\u0022` or `%0A`, because those are a JWT's own characters, so it is the
//!   tail of a longer word, and one behind more than three words glued to it by
//!   `_` or `-`: a search that tried each `eyJ` in a run of them would read the
//!   run once for every one;
//! - the lines of a private key's body with neither its first line nor its end;
//! - an IBAN in small letters, spaced other than in groups of four, or glued
//!   to what follows it, as MT940 writes an account and its currency
//!   (`:25:` and the IBAN and `EUR`), and a BSN written in groups
//!   (`1234.56.782`), glued to a letter, or after a `.`, a `,`, a `-` or a
//!   `_`, where it reads as part of an amount or a name;
//! - a key with no prefix of its own, as Cloudflare's from before 2026;
//! - a secret in a URL's path that no shape knows, where the caller has not
//!   named the segment before it with [`Shape::segment_after`];
//! - under a key the caller names with [`Builder::references`], a value
//!   written as a name is (`CORRECTHORSE`), and a value handed to
//!   [`Redactor::handing`] where it stands alone, as the caller asked.
//!
//! What it takes and need not:
//!
//! - the one word after a key, also where it is a word (`secret: yes`), and
//!   some values in source code (`token = other`, `'password' => 'required'`);
//! - the word after a flag named for a key, whatever it is (`--password
//!   later`), and under a key spelled as no word is, every word after `key=`
//!   up to the end of the line (`DB_PASSWORD=x connecting to db`);
//! - every line further from the margin than a credential's key above it, where
//!   that key is the first on its line and had a value or nothing there: also
//!   the lines of a stack trace below a header that was logged;
//! - everything after a quote or a here-document that opens a value and is never
//!   closed, as after `password=<<hunter2`, and a line that a known value or a private key joins to one of a
//!   value over several lines;
//! - a word after a key that YAML reads as a tag or an anchor, where the key is
//!   sure or the word reads as random (`api_key: !vault |`), but for the tags
//!   every YAML has;
//! - whatever is under a key that ends as a credential's does and is none:
//!   `next_page_token`, `cost_per_token`, `has_password`;
//! - after a private key that never ends, the lines of one word right after it,
//!   and the break before the line that follows;
//! - above the end of a private key that has no beginning, the lines of
//!   Base64 right above it, as many as 128, whatever they encode;
//! - a number of nine digits on its own that passes the 11-test, as about one
//!   in eleven do, and a country's two letters, two digits and the length of
//!   its IBAN in capitals that pass mod 97, as one in 97 do.
//!
//! # Names, and values shown on purpose
//!
//! A text that tells a person how to set a secret up names it, and a
//! program sometimes hands a person a value it made for them. Keys and
//! shapes take both, as they cannot tell a name from a value, or a value
//! given away from one that leaked. So the caller says which, and nothing
//! is left on a guess:
//!
//! - **references** ([`Builder::references`]): a name under a key the
//!   caller names (`secret = "NAME"`), and a marker that names a secret
//!   (`Authorization: Bearer [REDACTED:NAME]`), are left where the name has
//!   a form no random value takes: words of capitals and digits joined by
//!   `_`, which [`reference::is_reference`] says, for a program's own names
//!   of secrets too. Every other value under such a key goes as it would,
//!   and a known value goes within a name too;
//! - **values handed** ([`Redactor::handing`]): exact values, a token made
//!   for a person or a link signed for them, are left where each stands
//!   alone, and go where they are glued to more.
//!
//! # A text of its own, and values too short
//!
//! [`Builder::known_as`] gives some known values a fixed text of their own,
//! `<host>`, where the others are written as the marker. It is a wall as the
//! marker is, and is refused where it could not be one, or where it holds a
//! known value. Where known values that are written otherwise overlap, the
//! marker stands for both.
//!
//! [`Builder::shortest_known`] has no value looked for that is shorter: one
//! letter stands for every such letter of a text. Such a value is shown, so
//! [`Redactor::left_out`] tells which were left out, by name and never by value.
//!
//! # Telling that two secrets are one
//!
//! With [`Builder::marker_key`] each marker is drawn from the value it
//! stands for, `[REDACTED:~1f0c9ae2]`, so a reader of a log sees that two
//! places held one secret. It is an HMAC under a [`MarkerKey`], cut to 32
//! bits: whoever has no key learns that two are the same and nothing else,
//! and can test no guess at a short one.
//!
//! Whoever holds the key can, and so can whoever has texts of their own
//! redacted with it and reads what comes out. The key is one the caller
//! gives, or one drawn for the process, which tells nothing once it ends.
//!
//! # Beside the redactor
//!
//! - **What leaked** ([`Redactor::scan`]): the rule that found each secret
//!   in a text and the byte and the line it starts at, as a [`Sighting`],
//!   which holds nothing of the secret and may be printed anywhere.
//! - **What was taken** ([`Redactor::taken`]): the text each marker stands
//!   for. A secret the rules find where it is written plainly, as in a URL's
//!   path, is then known by its value where it is written otherwise: echoed
//!   in a page, or in a header no rule reads.
//! - **The gate** ([`Gate`]) checks a text once more, for the secrets the
//!   caller holds, before it is written, and hands back a [`Checked`] text:
//!   a type that holds its texts as `Checked` holds nothing that was not
//!   checked. It shares no code with the redactor, so a fault in one is not
//!   hidden by the other, and it reads a text as it is and as JSON, URLs,
//!   forms, XML, Base64, hexadecimal, quoted-printable and UTF-16 write one,
//!   broken over lines or not, [`MOST_LAYERS`] deep. It reads no other encoding,
//!   such as Base32.
//! - **Values learned while the process runs** ([`Learned`]): a token minted
//!   at run time, a secret read when it is first needed. They are held until
//!   they can no longer be valid, by a `lunarlight_clock::Clock`, and none is
//!   let go before its time, however many there are. A secret that carries
//!   when it expires, or whose value was learned with an expiry, is held
//!   [`Learned::MARGIN`] past it, however often it is sent. A
//!   [`LearnedBuilder`] says how they are held, before there are any. [`Kept`]
//!   holds every secret read through a `Secrets` port.
//! - **Matching by shape** ([`Alike`]): whether a recorded body holds what
//!   is taken again, where a service makes some values afresh on every run,
//!   with the first [`Difference`] as a JSON Pointer, each key the rules
//!   that ship would change withheld in it.
//!
//! # This, or `lunarlight_withheld`
//!
//! Use a redactor for what a machine writes and a machine may read again: logs,
//! recordings, request and response bodies. It removes the value and nothing
//! around it, keeps every space, and leaves a word it has no reason to doubt.
//!
//! Use `withheld` for one line shown to a person: a service's own words in an
//! error, or a setting on a page. It withholds what nobody vouched for, goes by
//! any name that has `key` or `user` in it, drops a whole query, and may reflow
//! the line. That is right for a settings page and would take most of a log.
//!
//! The PHP extension and the TypeScript package answer the same cases,
//! in `vectors/redact/`.
//!
//! With the `problem` feature, which is off by default, a [`RuleError`], a
//! [`TooMany`] and a [`Leak`] each explain themselves as a
//! `lunarlight_problem::Problem`. With the `trace` feature, also off by
//! default, a [`Redactor`] is a `lunarlight_trace::Scrub`: what every
//! attribute of a span, a log record and a metric passes through before it
//! is kept.
//!
//! The patterns are searched by a machine that is drawn up as a text is read,
//! which makes a log some three times faster. It keeps up to 256 KiB for each
//! pattern and direction, for each thread that searches at once; the rules that
//! ship add about half a megabyte in all. A build for WebAssembly leaves it out,
//! as it adds about 130 KB to a module, unless the `fast-patterns` feature asks
//! for it. The answers are the same with either.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod alike;
mod block;
mod checksum;
mod drawn;
mod error;
mod fields;
mod gate;
mod keys;
mod learned;
#[cfg(feature = "problem")]
mod problem;
mod redactor;
pub mod reference;
mod report;
mod rules;
mod scan;
mod shape;
mod sighting;
mod spared;
mod spelling;
mod stream;
mod taken;
#[cfg(feature = "trace")]
mod trace;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use alike::{Alike, Difference};
pub use checksum::Checksum;
pub use drawn::MarkerKey;
pub use error::{RuleError, TooMany};
pub use gate::{Checked, Gate, Leak, MOST_LAYERS};
pub use keys::Keys;
pub use learned::{Kept, Learned, LearnedBuilder};
pub use redactor::{Builder, Field, MOST_DEPTH, MOST_VALUES, Redactor, Under};
pub use report::Report;
pub use shape::Shape;
pub use sighting::Sighting;
pub use spelling::{Spelling, spellings, spellings_in_either_case};
pub use stream::Stream;
