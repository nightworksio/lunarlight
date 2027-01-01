# Lunarlight — specification, L2 engines that read what people write

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines that
read and write what a person writes for others to read: a message in
every language, source code, Markdown, a CODEOWNERS file, a calendar, and
the texts of a program told apart as prose and tokens.

The others are in [L2 engines](l2.md), [L2 engines that speak to
services](l2-services.md) and [L2 engines that read the web](l2-web.md).

## L2 `lunarlight-messageformat` (Rust + TS + Go + Swift + JVM, ext + c + python)

- Parse, validate and format ICU MessageFormat 1 and Unicode MessageFormat 2,
  through one syntax tree and one validator.
- The CLDR plural and ordinal rules of every locale, with CLDR's samples of
  the numbers each category is for, always built in: the table is 14 KB.
  `PluralRules::samples` gives each category's `@integer` and `@decimal`
  samples, at most 8 of each, ranges kept as written, entries with an
  exponent left out, and whether CLDR's list goes on. Which way a locale
  is written is `lunarlight-locale`'s.
- Validation answers with the arguments a message uses and their types, the
  plural categories its locale requires, whether its markup is paired, and
  every syntax error with its position.
- An application's functions are a map from name to function, and the host
  lists their names. A function resolves a value: its value and options, its
  text or the error that stops it, its direction where it knows one, whether
  it selects, and the errors it recovers from; text alone is a value that
  does not select. A function that selects is asked `select(value, keys,
  locale)` with the keys the variants have for it and the locale the
  message is written for, and answers those it matches, best first, and
  those it finds bad, each a `bad_variant_key`. An operand is the
  value and options alone, and an option's value is resolved as an operand
  is.
- A function fails by one of MF2's five kinds of a function's error, in
  every language: `bad_operand`, `bad_option`, `bad_selector`,
  `bad_variant_key` and `unsupported_operation`.
- A formatter calls the application's functions, to format and to select,
  at most `Formatter::MOST_CALLS` (64) times in one message; each call past
  it is a `too_many_calls` error, written as its fallback or matching no
  key, and the rest of the message is written as before. A name the host
  did not list is an `unknown_function`, and no call.
- Number, date and list formatting are behind a feature each, over ICU4X, whose
  locale data is most of the size. Currencies are the application's to supply,
  as ICU4X formats none stably. The TS package writes numbers and lists from
  `locales.txt`, which carries the same data of ICU4X, and dates with the
  runtime's `Intl.DateTimeFormat`, whose release of CLDR is its own.
- gettext's `Plural-Forms` header of a PO file: read within bounds with GNU
  gettext's grammar, evaluated for a count in 64-bit unsigned arithmetic as
  gettext evaluates it, and matched with the CLDR categories of a locale,
  with every place where the header and CLDR disagree. A count handed over
  as decimal text is read by `PluralForms::count`, which refuses anything
  but the digits of a 64-bit unsigned number (`NotACount`).
- `messageformat::placeholder` reads the placeholders of ICU, MF2,
  Laravel, Mustache, i18next, vue-i18n, printf, Android, Apple and both
  Python syntaxes, each with its bytes, kind, format and conversion,
  refusing an unterminated or unknown one at its place, and `compare`
  holds a translation's to its source's; it is Rust alone. `Style::compare`
  holds Laravel's by their keys, since Laravel replaces a key and leaves
  the text against it: `:nм` is the key `n` and text, and so is `:nmin`
  beside it. `laravel_with` and `compare_laravel_with` are told the keys an
  application passes, so `:nmin` is `n` and text wherever `n` is passed; a
  key they are not told is compared as without them, unless it begins with
  one they are. `android` reads
  a string resource with its escapes and quotes, and `android_text` the text
  they give, for a caller that has read them.
- `messageformat::laravel` has the forms Laravel's translator chooses
  between for a count in each locale it names, by the table of its
  `MessageSelector` and not CLDR's, as a `PluralForms`; a locale is matched
  whole, as Laravel matches it, and one it does not name has one form. It
  is Rust alone.
- `laravel::Choice` reads a plain message as Laravel's `MessageSelector`
  does: the segments between its `|`, the condition each begins with, and
  the segment a count takes. `Choice::coverage` says for each of CLDR's
  categories in a locale whether every count of it, some or none takes a
  segment that is its own, with the first count that strays.
- A count strays where it takes a segment whose condition names counts
  that neither CLDR nor the rule Laravel has for the locale puts it with.
  Every count is accounted for by the few that stand for the rest, which
  the rules' own moduli and numbers say, so a range costs the same
  however wide it is.
- `placeholder::i18next_with` reads i18next's with the delimiters a project
  sets for its values; an empty one is i18next's own, `{{` or `}}`.
- `placeholder::lenient` reads a text of no known syntax for every span
  any of them reads, and its tags, refusing nothing, with overlaps settled
  by the first and then the longest and each syntax bounded in its
  refusals.
- `Pseudo` writes a message of MF1 or MF2 as a pseudo-localised one of
  the same syntax, so an interface is tried before it is translated. The
  source is written byte for byte and only the text of a pattern anew:
  every argument, key, option and markup stays, and so does a tag in a
  text, as `<b>`, from its `<` to its `>`.
- Its options are whether `a` to `z` and `A` to `Z` are written as the
  accented letters of `Pseudo::LOWER` and `UPPER`, the share in 100 each
  text is lengthened by, 200 at most, and the brackets around all a
  message says. A bracket is 16 bytes at most and holds no control
  character and none of ``{}#'\|.<>:``. `accented`, `bracketed` and
  `expanded` are presets, and options past a bound are refused by its
  kind.
- Each text is lengthened by itself: `~` is written the share of its
  characters that are not blank and of no tag, rounded up, after the last
  of them. A character that is no ASCII letter stays, so text in another
  script is lengthened and bracketed alone. The brackets go around the
  whole pattern, and around each variant's in a `.match` of MF2.
- What `Pseudo` writes reads back with the arguments, variants and markup
  of its source, and one over the 65536 bytes a message is read within is
  refused as `pseudo_too_long`. Written again it keeps its accents and is
  lengthened and bracketed once more.
- `Message::said_in` is where in a text those patterns are, one for each
  variant of a `.match`: what a caller may put something of its own around,
  as `textmark` does a name. It is Rust alone.
- `Pseudo::laravel` writes a plain message of Laravel, read as `laravel`
  reads it. Each segment is written by itself, in the brackets, within
  the space around it; its condition, each `|` and each placeholder
  `placeholder` reads of Laravel stay. What is written has the
  placeholders of its source, no more and no fewer.
- A segment without a condition that would begin with one in its
  brackets, as `5` in `[` and `]`, is written without them. A bracket
  that ends or begins with a letter, a digit or `_` is left out next to a
  placeholder it would make another of, and the closing one after a colon.
- The other syntaxes `placeholder` reads have no writer. For one of them,
  or of a caller's own, `Pseudo::keeping` writes a text around the ranges
  of its bytes the caller says to keep: they stay, count for no length and
  are read for nothing. The rest is one text, lengthened once, with its
  tags as they are, and the brackets go around the whole. A range out of
  order, past the end or within a character is refused as
  `keep_out_of_place`; two may touch.
- `Pseudo::write_keeping` and `Pseudo::laravel_keeping` write a message of
  MF1 or MF2, or of Laravel, around the ranges its caller found in its
  texts, as an entity of HTML: what is in them is written as it is, with
  the escapes of its syntax, and counts for no length. A character is in
  a range by the byte the source writes it at, after an escape's `\` or
  the first of two apostrophes, and a range may reach over what is
  written as it is in any case.
- In PHP the extension's classes answer as the crate does. A TypeScript
  package answers the same; the module does not carry it, so in TypeScript
  the package is the engine on its own.
- Vectors: the MessageFormat working group's MF2 conformance suite, and ICU
  cases for MF1.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments. What should be where a syntax error is has a
  name, `Expected` for a message and `PluralFormsExpected` for a header, and
  a message of its own. A text given as a count is private in it.

## L2 `lunarlight-catalog` (Rust only)

- A catalog is a directory, `messages/` beside a crate's manifest.
  `catalog.toml` says what it is of, `en.toml` holds each message in
  English, and `nl.toml`, `pt-BR.toml` and the others each hold it in the
  language they are named by, in the one spelling of its tag.
- A message has an id, the prefix and its key path
  (`locale.tag.too_long`), a `note` for whoever translates it, and the
  message in MessageFormat 2. Each argument is declared with its kind,
  one of `said`'s, and with `shown`, `public` or `private`; a file that
  leaves either out is refused.
- A message may say `most`, the most characters it is in any language,
  a character a Unicode scalar value. `check` counts the text as it is
  sent: the longest variant, each argument as long as its own `most`, and
  two isolating marks around each value in a language read from the
  right. A longer message is `too_long`; an argument of a message that
  has a most and declares none, or a value of no known length, is
  `unmeasured`. A private argument counts as no fewer than `[withheld]`,
  and a length of time's `most` is in characters as written.
  A message given as an argument counts as its `most`: the most that
  message writes at its longest variant, a number in it as long as its
  own `most`.
- A translation has its message, a `state`, `draft` or `reviewed`, and a
  `source`, the first 16 digits of the SHA-256 of the English it was made
  from.
- `Catalog::read` takes the files as text, within `Limits`, and refuses
  one that is not written as a catalog's is, with its file, line and key.
  The caller reads the disk.
- `check` finds everything at once. A `Finding` is a fault: a message that
  is not MessageFormat 2 or lacks a plural of its language, an argument
  that is not declared, not used, or written as another kind, a
  translation whose arguments or markup are not the English's or whose id
  is of no message, a group of the settings no message is in, and a
  retired id that is said again or leads nowhere.
- A group listed under `sentences` in `catalog.toml` is read in English by
  a stranger, as a problem's document has it. A private argument in one is a
  fault, and each is written as `said`'s `Sentence`.
- Or it is work: a translation that is stale, missing or a draft. It is no
  fault, so the English can be reworded by whoever reads no other
  language. `FindingKind::is_fault` tells the two apart.
- `check_translation` finds the same of one message in another language, a
  `Translated` held to its `Entry`, with no catalog around it. Its ids have
  no prefix, which a catalog alone says.
- A retired id is listed in `catalog.toml` with the version it was retired
  in and its successor, and stays listed for as long as the catalog does,
  since a log or a client of an older version may hold it.
  `dropped` compares a catalog with an earlier version of it, and finds an
  id of that one which this one lists nowhere.
- With the `generate` feature, `Catalog::code` writes a Rust module and a
  TypeScript one, a function for each message that writes the English and
  gives its arguments to `said`. A message that needs a locale's data in
  English, a date or a currency, is refused and not written otherwise.
- It writes a Python module, and a Go, a Swift and a Java file, too, whose
  functions answer the English as a text, as none of those languages has
  `said`. A message that needs what `said` writes, such as a list or a
  quoted text, is refused there. A type in Swift and a class in Java hold
  the functions, named after the file. A message of no arguments is a
  constant in Java.
- What an `Error` says is a message of the crate's own catalog, and `said()`
  its id with its arguments. A `Finding` is in English alone.
- `:lunarlight:quoted` writes a text in double quotes with what hides in
  it escaped, as Rust's `Debug` does.
- A text says whose it is, by `holds`: a `name`, the same in every language,
  or somebody else's `words`, which a colon or a quote introduces wherever
  they are shown. `check` finds one that says neither, and words that are
  bare. A sentence of our own is an argument of the kind `message`.
- Words an application wrote itself, such as a phrase of its settings, are
  an argument of the kind `phrase`, `said`'s `Phrase`. `render` writes one
  as it is in every language, so the sentence it is in stays in its
  reader's language. It needs no `holds`.
- `Catalogs` holds the messages of several catalogs, a later one's in the
  place of an earlier one's of the same id, and refuses one with a fault.
  `render` puts a `Said` into a language: that one, what is left of it as
  subtags are dropped (RFC 4647, 3.4), or English.
- A translation that is stale or a draft is passed over unless `drafts`
  asks for it, and so is a language that cannot write a value. A sentence
  is in one language, a message within it too.
- A length of time is said in the largest unit it is a whole number of,
  `an hour` or `3 days`, and a size in bytes. Their words are the messages
  `catalog.lasting.*` and `catalog.size.bytes` of this crate's own catalog,
  in English and Dutch; a catalog added with the same id words them as it
  likes, and a language with no words for them is passed over.
- A withheld argument is written `[withheld]`. A value is isolated by
  Unicode's marks in a language read from the right.
- Features: `numbers`, `lists` and `dates`, as `messageformat` has them.
- Vectors: `check/`, what is found in a catalog's files or why one is
  refused, `translation/`, what is found of one message in a language,
  `lasting/`, a length of time and a size in each language, and `source/`.

## L2 `lunarlight-facts` (Rust only)

- Facts about source code, read by a real parser per language, each behind a
  feature: PHP, TypeScript/JavaScript and Rust. Blade templates are behind a
  feature too: a scanner of the crate's own finds their directives, echoes,
  components and text, and the PHP parser reads the PHP in them, with every
  fact at its place in the template. A comment of Blade's gives nothing but
  itself wherever it stands, and what PHP's own tokens say is a string or a
  comment ends no arguments.
- The HTML of a Blade template and of a PHP file is read as a Vue
  component's is: an element is a call whose arguments are its
  attributes, the text between tags is output, and what a script or a
  style sheet holds is no text. An attribute that PHP or an echo is in
  joins its text with what the PHP gives.
- An element of a Blade template whose name an echo writes,
  `<{{ $level }}>`, has no name, as a call whose callee is worked out when
  the code runs: the echo is read as one in the text is, in its closing tag
  too.
- A template is read as `BladeCompiler` of Laravel 9 to 13 compiles it. A
  directive in an element's attribute is one, a part of the joined value, and
  ends by its parentheses whichever quotes they hold. A component's attributes
  are taken before directives are compiled, so there one is text, and so is
  `<?= … ?>`. PHP ends where its own tokens say, and `<?` alone is text.
- A block of PHP in a template may be half of a statement, `<?php if ($a): ?>`
  or `@php } @endphp`. Each is read by itself, as if what it takes from the
  others were there. What PHP cannot read however they are joined is an
  error; an `endif` that no `if` opens and a `break` in no loop are not told.
- One model for every language: calls with their callee, arguments and
  location; declarations, a function's with its parameters; attributes and
  decorators; string literals with their syntactic position; returns and
  throws; the names given values, each with where in the value a pattern
  takes it from; imports; comments. A value says what it is made of: the
  operands of a concatenation in their order, the values a `?:`, a `??` or
  a `match` chooses among, and which parameter of which function it is.
  The language's own syntax tree stays reachable for what the model leaves
  out.
- Every comment, with its kind (line, block, doc, or markup: Blade's
  `{{-- --}}` and HTML's `<!-- -->`), its text between its
  marks, its place, and the innermost declaration whose bytes hold it, so
  a tool can say which fact a comment sits on. PHP's come from its tokens,
  a script's and a Vue expression's from the parser, and Rust's, which the
  parser lets go of, from a walk over the source.
- The directives of a tool in the comments, `<tool>-ignore-next-line` and
  a region from `<tool>-disable` to its enable among them, through
  `lunarlight-directive`: what each covers and the outermost fact on its
  first line. One that covers nothing is answered as such. A comment
  after code covers its own line, and JSX's `{/* … */}` alone on its line
  is no comment after code.
- Lookups over the facts of one source, each put in order once so that a
  lookup takes the logarithm of their number: the call a value is, the
  literals inside a value, the declarations around a fact from the
  innermost out, and the last binding of a name before a call in the
  innermost declaration around it that has one.
- A fact's `Location` holds its byte range and a `lines::Position` whose
  column counts characters, and `doctor`'s `Location` is made from it.
- Fast enough to run over a whole large application on every commit: a full
  pass takes seconds. A benchmark holds it to that.
- What is wrong is an `ErrorKind`, the same in every language: `syntax`,
  `refused` by the language once it is read, `nesting_too_deep`,
  `unreadable_token` or `unknown_language`. The word a parser has of its
  own is beside it.
- Why a part of a source is not read is a `Reason`, one for each refusal the
  crate itself makes and `Parser` with a parser's own words. Each is a
  message of the crate's catalog, and `said()` its id with its arguments; a
  parser's words are private in it, since they may quote the source.

## L2 `lunarlight-markdown` (Rust only)

- Markdown read into its tree with the bytes every node is written in, so a
  tool that changes one part of a document leaves every other byte as its
  author wrote it. CommonMark, with GFM and MDX each an option, over
  `markdown-rs`, whose tree is handed on as it is.
- The parser stops the process on some documents rather than refuse them,
  and wasm cannot catch that, so each is refused before the parser sees it.
  Behind the guards, where a panic unwinds (a native target by default),
  one the guards do not know of is caught and the text refused as
  `syntax` at its start; on wasm and with `panic = "abort"` the guards
  stand alone. The ones known:
  front matter is found here and read as blank lines; a list item that
  starts where a code block or a raw HTML block of another list's item is
  still open is refused (`open_block`), and so is a line of `=` or `-` that
  underlines nothing straight before text with an underline of its own
  (`loose_underline`), wherever it is written, and a line that opens a
  container straight after a table and starts with what the parser reads
  on past the line's end for (`unended_table`); and an MDX document in which
  a JSX element and a link's bracket cross, or in which an element is still
  open where a heading ends, is refused. So is one in which that cannot be
  told (`crossing`): where a block with a `<` holds a link that may lead by a
  backtick, a brace or a `<`, or, with GFM, a tag whose value ends in an
  address with a bracket straight after the tag. A character reference with
  no `;` at the end of an attribute's value, and the opening mark of a
  `CDATA` section that breaks off, are refused too (`unfinished`).
- Where an MDX import or export ends is found by its brackets and where its
  strings, comments, regular expressions and JSX start and end, so a quote in
  a regular expression or in an element's text is a character; it is read
  once however many blank lines it holds. A fuzz target over every
  combination of the options holds the guards to what they refuse.
- One document the parser stops on is read, as wrapping a paragraph writes
  it: a link's or an image's title, or the label of its full reference, with
  a space or a tab before one of its line ends. What is said of a title here
  holds for the label. The parser leaves those blanks out of a title, so it
  is handed the text without them, first those of all that may be a title,
  which tells what is one, and then those of the titles alone. Every position
  is as written, and a blank that is in no title counts as it does elsewhere.
- Where that cannot tell whether what may be such a title is one, the
  document is refused (`unclear_title`): in an image's description, which the
  tree has as text alone, after one of two brackets that may end it, and in
  a label of over 999 bytes. So is what may be an image's title over more
  than one line with an email address in it, with GFM, which the parser
  stops on too.
- With GFM the parser stops on a link whose text starts with a `^` and an
  image, as in `[^![a](b)](c)`. It is read the same way, the `^` handed over
  as another mark and put back, and refused (`unclear_link`) where an
  image's description may hold one.
- The size and the depth of what is read are bounded, 256 KiB and 128 by
  default. The parser's time grows faster than the text for some shapes, so
  its lines are bounded too (`too_many_lines`), 10,240 by default, and so
  are the marks in its text (`too_many_marks`): those of a paragraph times
  its length, 2^25 for all together, and the cells and rows of its tables, 6,144.
  Each grows with the size allowed. A tree is walked and let go of without
  recursion.
- Front matter in YAML (between `---` lines) or TOML (between `+++` lines):
  its text fields, each with where its value starts, and one of them
  changed with every other byte as it was. YAML is read and set by
  `lunarlight-yaml` within the document's limits, so what it refuses is
  refused by its name (`Kind::Yaml`): a tag unless `Options::yaml_tags`
  takes it, a merge key, a key written twice or one that is no scalar, and
  a value reached through an anchor or an alias; a value the core schema
  reads as no text, such as `12` or one written as nothing, is no field.
  `Options::yaml_quoting` says which readers a text set in YAML is quoted
  for, those of YAML 1.1 where a site's generator reads it.
  TOML is read by `lunarlight-toml`, so front matter whose structure it
  refuses is refused, as is a number, a date or a time that is not spelt
  as TOML spells one, where it is written. A new value is written in the
  field's own style, between double quotes as that crate writes a string,
  and a value that cannot be written so that it reads back as itself is
  refused.
- `links` finds every link and image of a document, for a tool that holds
  a translation to the links of its source: its kind (`inline`, a `full`,
  `collapsed` or `shortcut` reference, an `autolink` between angle
  brackets, a `literal` bare address with GFM), where it leads, its title,
  and the bytes of all of it and of its text.
  A link is what the parser reads as one, so code, HTML and an escaped
  bracket hold none, and a reference with no definition is none. A
  reference leads where the first definition of its label says, and has
  that label as the parser matches it: its case folded and its space made
  one, but for the first space within it, which the parser leaves out
  where the label starts with none (`foo bar baz` is `foobar baz`).
  The definitions are listed beside the links, since a translation that
  drops one unlinks its references. A link in a link's text or in an
  image's description is not listed, and an image's text is not told
  where its bytes hold `](` more than once. `Link` and `Definition` show
  where they are and never where they lead.
- `chat` writes Markdown in the markup a chat target reads, which its
  caller describes as a `Profile`: how it escapes text, how it writes a
  link, a heading, emphasis and code, which characters start a mention,
  and how long one message may be. What is written is inert whoever wrote
  the Markdown: raw HTML is shown as its text, a link to anything but the
  web or mail keeps only its text, every link shows its target, written so
  that the target reads no entity into it, and no sigil mentions anyone.
  A link the target reads as a mention is its text alone, in every
  spelling of its address that a browser opens as the same one, which
  `url` tells.
  `Profile::chunk` cuts a long text into messages that each fit the
  target, never inside a grapheme, measured on the message as it is
  written. `Profile::chunk_fitting` cuts to a test of the
  caller's own in place of the profile's lengths, such as the size of the
  request the message is sent in, into the fewest parts that pass it; a
  text it cannot cut small enough is `TooNarrow` with no limit named.
  Places and links are walked once, and a block is cut only where a run
  that fits ends, each found by `chat::longest`, so a cut takes time and
  memory about in proportion to the text, however deep the elements
  around it. `chat::longest` is the search the parts are packed by, for a
  caller that packs something else into its messages.
  A profile may cut as a last resort (`LastResort::Cut`), so a piece no
  part holds is written plainer, and a single character wider than a part
  is a part of its own. The `_or_literal` forms never fail, writing
  refused Markdown as its text, cut at line ends, words, then graphemes,
  and saying why.
  A profile with backslash escapes that shows each link under its own
  target may keep that target as written (`targets_as_written`), a
  backslash only before what the text could read as a mark, for a target
  that shows a backslash in a link's text.
  The oracle that judges whether a message a profile wrote is inert,
  sharing no code with the writers but `chat::starts_a_reference` and the
  reading of a percent-escape, for a caller's tests and fuzz targets, is `lunarlight-testkit`'s, behind its
  `markdown` feature (L4).
  A profile borrows every part of it and each of its settings is a
  `const fn`, so a profile known when a program is written is a constant,
  and one read from a configuration borrows the text it was read from.
- `escaped` writes any text as Markdown that shows it as it is, a
  backslash before each ASCII punctuation character, in every build, and
  `unescaped` reads CommonMark's backslash escapes the other way: a
  backslash before an ASCII punctuation character is left out, any other
  is kept, and the text is borrowed where it holds no escape. It is the
  one reading of escapes in the crate, which the chat's oracle reads a
  link's target with too.
- `html`, a feature that is off by default, reads HTML that a stranger
  wrote, over `lunarlight-xml`'s HTML reader, into Markdown, into plain
  text, or into one line of text. Nothing in it is run or fetched: a
  script, a style, a frame and the document's head are left out with what
  they hold, an image is its description, and a link to anything but the
  web or mail is its text alone. The Markdown holds no HTML and no link
  that was not one in the HTML, and neither its text nor a link's target
  holds an `&` that CommonMark would read as a character reference: one
  is escaped where a reference CommonMark decodes starts at it (a name of
  HTML5's list, or `#` and a number, then `;`), once the text after it is
  written, and no other `&` is. An `&` is looked past no further than the
  32 bytes the longest reference takes. A carriage return a reference
  gives, which the reader does not make a line feed as it makes a raw
  one, is written as a space in every form and every element, as a
  browser shows it, and a NUL is left out, as a browser leaves it out:
  Markdown would read the one as a line's end, in a fence or a code span
  too, and the other as U+FFFD. Plain text, of `html::text`, `line`
  and `text_flattened`, leaves out every other C0 and C1 control a
  terminal acts on, an escape or a bell, and keeps a tab and a line feed;
  a form feed is a space. The controls of direction are kept, as a text
  in Arabic or Hebrew needs them. The chat profiles keep their
  broader rule, which their dialects need, and read each run of letters,
  digits and `#` once. Time and memory are
  linear in the text times the depth. `html::text_flattened` reads a
  page whose every word a caller wants into plain text and refuses
  nothing: no size bounds it, and an element that would nest past the
  depth it is given is read beside the deepest, as a browser puts it,
  through `lunarlight-xml`'s `Options::flat`, so its text is kept and
  nothing nests deeper. The depth bounds the time, not what is read:
  nothing is read by calling itself, so no depth overflows the stack, and
  the time is linear in the text times the depth, which grows with the
  square of a hostile text's length where the depth is unbounded.
  Every block an HTML list item holds stays in its item,
  and the Markdown reads back into the lists, items, quotes, rules,
  headings, code blocks and paragraphs the HTML shows. All but `html` is
  the default feature `parse`: a build without the default features that
  takes `html` alone, wasm among them, brings neither `markdown-rs` nor
  YAML nor TOML, and reads the lines it writes without the parser.
- `html::render`, with `html` and `parse` both, writes Markdown as an HTML
  fragment as CommonMark's reference renderer does, with GFM's tables,
  task lists, strikethrough, bare links and footnotes (numbered by their
  first reference, in a section after the rest, as GitHub writes them)
  where `Options::gfm` reads them. The document is read by `parse`, with
  every guard and limit it holds. Text is escaped by `lunarlight-xml`'s
  `HtmlEscape::text`, a value by `HtmlEscape::escape`, and a target is
  percent-encoded as CommonMark writes it. Safe by default: raw HTML is
  shown as its text (`Raw::Shown`) and a link or an image whose scheme is
  not `http`, `https` or `mailto` is its text alone (`Schemes::Safe`);
  `Raw::Kept` keeps the HTML, through GFM's tag filter where GFM is read,
  and `Schemes::Any` every target. `Options::links` names a plain
  `fn(&str) -> Cow<str>` that each link's target, and no image's, is
  passed through first, such as one that writes `guide.md` as
  `guide.html` for a site of documents; what it gives back is
  percent-encoded and held to the schemes as the document's own target is.
  A plain `fn` keeps `Options` a `Copy` value with a `Debug`, and a twin
  takes a function of its language in the same place; the vectors name the
  function by a word each runner writes alike. Its vectors hold the
  CommonMark spec's examples and the GFM spec's examples of its extensions,
  each at a pinned version and each section a file, compared as an HTML
  reader reads them and under the specs' CC-BY-SA 4.0; an example the
  parser cannot give the answer to is left out by its converter with its
  reason.
- An error is a kind, a byte offset and a line, never a part of the
  document. Behind the `problem` feature it explains itself as a `Problem`.
- Rust only, as `facts` is: the tools that change documents are Rust. Its
  vectors hold the answers another implementation would give.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L2 `lunarlight-codeowners` (Rust, ext)

- A CODEOWNERS file read as GitHub, GitLab or Forgejo (and Gitea) reads
  it, each as the forge's own code reads it where that and its
  documentation differ: the rules, GitLab's sections with their optional
  flag and approvals, each line the forge skips with its reason, and the
  rules that decide a path's owners. The forge is the `forges` crate's
  `Forge`, re-exported, and `places(forge)` says where each forge looks
  for the file.
- GitHub's and GitLab's patterns are `glob`s, GitLab's with classes and
  escapes; Forgejo's are Go regular expressions, matched by an engine
  that never backtracks. GitHub skips a line whose pattern holds `[` or
  `\`, and reads a `]` alone as itself.
- The file is a stranger's text, read within `Limits` (3 MiB, 4000 lines
  and 100 owners on a line by default, and a pattern of at most 4096
  bytes, which a caller sets lower): a file past a bound is refused
  whole, as reading part of it gives owners the forge does not, and a
  line past one is skipped.
- `Codeowners::write` writes the file as its forge read it: the rules
  alone, in order, GitLab's headings where what an entry is under
  changes, so that reading it again as the same forge gives the same
  rules, sections and owners of every path, and skips nothing.
- Whether an owner exists is the forge's to say. An `Error` holds numbers
  alone, and behind the `problem` feature it explains itself as a
  `Problem`. What it says, and why a line is skipped, is a message of the
  crate's catalog, in which what the file writes is private. Vectors under
  `vectors/codeowners/`.
- In PHP `Lunarlight\Codeowners\` is the extension's, over the crate: a
  `Codeowners` read for a `Forge`, its `Rule`s, `Section`s and `Skipped`
  lines each an object, and `owners($path)` the `Ownership` of a path.

## L2 `lunarlight-prose` (Rust + TS, ext)

- Whether a text is prose or a token. `kind(text, &Thresholds)` answers
  a `Kind`: `Prose`, `Url`, `Email`, `Path`, `Identifier` with its
  `Style` (snake, SCREAMING, kebab, camel, Pascal or dotted),
  `CssClasses`, `Number`, `Color`, `Pattern` with its `PatternKind` (a
  date or printf), `Mime`, `Regex`, `Symbol`, `Blank` or `Other`. Each has a
  name in snake case, which the twins and the vectors write.
- The kinds are asked in one order and the first that fits is the
  answer: blank, URL, email address, media type, path, number, colour,
  pattern, regular expression, class names, identifier, symbol. A number
  has an exponent, `1e10`, or is one of code in another base, `0xFF`,
  `0b1010`, `0o755`; a colour is `#` and three, four, six or eight hex
  digits, as CSS writes one. So a text that
  fits two has one answer in every language: `image/logo.png` is a media
  type, `/usr/bin/` a path, `%d` printf's, `btn-a` an identifier and
  `btn-a btn-b` class names.
- A text that fits none is `Prose` where it meets the `Thresholds`: the
  fewest letters (2), the fewest words (1) and the least share of its
  characters that are letters (0.5), each of which a caller sets. So one
  capitalised word, `Save`, is prose. A text that misses one is `Other`:
  the reader is not sure, and says so.
- A URL is one `url` reads, held first to the shape a person means by
  one: no white space, and a scheme with `//` after it or one of the few
  that take none, such as `mailto`. An identifier's words are those
  `named` finds, so camel and Pascal case are two words or more.
  Letters, digits and white space are Unicode's, so prose in any script
  is prose.
- A date pattern is read in the letters of `strftime`, of ICU and Java,
  and of PHP's `date()`. Nearly every letter is a pattern letter in the
  last two, so each asks for more than letters: no letter twice, two
  fields of a date or a time, and runs or single letters set apart.
- A regular expression is told by its delimiters, or by two constructs
  of one in a text without white space. Nothing runs one: each reader
  passes over the text a fixed number of times, and only the first
  16 KiB of a text are read, so a hostile text costs no more than its
  length.
- The grammars' tables are in `tables.json`, which the twins' tests
  read. Vectors under `vectors/prose/`.
- The fuzz target `prose_kind` tells any text what it is under any
  thresholds: the same however often it is asked and for the bytes it
  reads alone, with and without the white space around them, and the
  thresholds decide between prose and other only.

## L2 `lunarlight-ical` (Rust + TS, ext)

- iCalendar (RFC 5545) files read within bounds and written. A file is
  read from bytes, one calendar or a stream of several, within limits of
  its bytes, a line once its folds are joined, its components, its
  properties, its parameter values and how deep components nest. A line
  ends at `\r\n`, `\n` or a lone `\r`; folds are joined before a line is
  read as UTF-8, so a character a writer cut in two reads whole. A line is
  read as RFC 5545's grammar writes it, a parameter's value with RFC
  6868's `^n`, `^'` and `^^`, and one that is not, a component left open
  or closed out of turn, and a property outside every component are each
  refused with the line. Names are held in upper case; a component nothing
  types is kept whole.
- `Calendar::events` reads each `VEVENT`: its `UID`, `DTSTAMP`,
  `SEQUENCE`, `DTSTART`, `DTEND` or `DURATION`, `SUMMARY`, `DESCRIPTION`,
  `LOCATION`, `URL`, `STATUS`, `TRANSP`, `RRULE`, `RDATE` (a time or a
  period), `EXDATE`, `RECURRENCE-ID` (with `RANGE=THISANDFUTURE`) and
  its `VALARM`s, every other property and component kept as written. A time is a day, a moment in UTC,
  a wall-clock time in the zone its `TZID` names, or one in no zone; a day
  written without `VALUE=DATE` is a day, and a `TZID` on a time in UTC is
  passed over. An event is not read where a time it is placed by
  cannot be, or where it has both an end and a duration; any other
  property that cannot be read as its type is kept as written. A length
  has one spelling.
- A rule is all of RFC 5545's, read strictly (each part once, each value in
  range, no combination RFC 5545 forbids) and written in one spelling; the
  times an event recurs by keep it from being read where they cannot be, or
  are a day on an event of times or the reverse. `Calendar::occurrences`
  expands each event within a window of instants: on the wall clock of its
  start, a time the clocks skip moved on by the gap and one they repeat
  the first, its start the first time and counted, each time once,
  `EXDATE`s taken out, overrides put in, `THISANDFUTURE` moving the later
  times. A rule names at most 10,000 times, none before the earliest that
  can reach the window, and examines at most a 400-year cycle of days, from
  the window where it has no `COUNT`; the walks of one expansion, its
  zones' among them, name at most 200,000 times and take at most 32
  cycles' steps together (a day examined, or a time of day a rule lays
  out), each `RDATE` a time and each `EXDATE` a step; an expansion answers the earliest 10,000 occurrences, holds no more
  than one past them at once, and walks no rule past the latest it holds;
  a bound met cuts the answer short and says so, rather than failing. A
  `TZID` is the file's `VTIMEZONE`, else the caller's lookup, and a name
  neither knows passes its event over (`zone`), as does one over 256 bytes
  (`value`).
  `Calendar::with_time_zones` writes a `VTIMEZONE` from the database for
  the years the events' times span, each change of offset as an `RDATE`.
- An event that cannot be read, or that names a zone nobody knows, hides no
  other, as an invitation is a stranger's and a calendar is read again and
  again. `events`, `occurrences`, `alarms` and `busy` each leave it out whole
  and say why, with its line (`unread`); an override left out leaves the time
  it replaces as its event has it. Each `TZID` is looked up before a time is
  worked out. `strict` refuses in its place, for the first of the file.
- A time that is taken is never called free in silence: `Busy::periods`
  refuses where an event is left out, or where the answer is cut short
  (`cut_short`), and `Busy::at_least` is what is known to be taken.
- An alarm is read strictly: an `ACTION` and a `TRIGGER` once each, a
  `REPEAT` and a `DURATION` together or neither, a trigger a length from
  the start or the end (`RELATED`) or a moment in UTC; one that cannot be
  read keeps its event from being read (`value`). `Calendar::alarms` lists the instants
  the alarms fire at within a window: a length's days on the clock of the
  event's times and its hours exact, an alarm set from a time for each
  time the event happens (an override's own for the time it replaces), one
  set at a moment once, each with its repeats, none for a cancelled event;
  the events are expanded in the window widened by the furthest an alarm
  reaches, repeats before the window are counted past rather than walked,
  and at most 10,000 are answered, after at most 1,000,000 instants worked
  out, cut short and said so; every firing shares its alarm.
- `Calendar::free_busy` reads each `VFREEBUSY`, its times moments in UTC
  (any other refused, `value`), an `FBTYPE` it does not know read as
  `BUSY`, its stretches held sorted with those of one type that overlap or
  touch merged; `with_free_busy` writes one `FREEBUSY` for each type.
  `Calendar::busy` takes each time an event happens within a window, but
  of a `TRANSPARENT` or `CANCELLED` one: `BUSY-TENTATIVE` where it is
  `TENTATIVE`, else `BUSY`, cut to the window, merged as a `VFREEBUSY`
  holds them, and cut short where the expansion is.
- Writing escapes a text (`\\`, `\;`, `\,`, each line break as `\n`, other
  control characters but the tab left out), writes a parameter's value
  with RFC 6868 and quotes it where it must be, and refuses a name that is
  not letters, digits and `-` and a value written as it is that holds a
  control character, so no value starts a property of its own. Lines are
  folded at 75 octets of UTF-8, never inside a character, and end in
  `\r\n`. Nothing that holds a value prints it. Errors explain themselves
  through `problem` behind a feature. Vectors under `vectors/ical/`.
- The TS package reads and writes the same files with its own code and
  answers the same vectors: a `When` holds a time's parts and its form, a
  moment in UTC from a `Date`, and nothing that holds a value shows it
  when it is logged.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.
- In PHP `Lunarlight\Ical\` is the extension's, over the crate: a value of
  a calendar is behind a method, and an instant is to the microsecond.
