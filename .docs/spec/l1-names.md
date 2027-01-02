# Lunarlight — specification, L1 names

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values that
read and write what names one thing: a version, an identifier and a URL.
The other written forms are in [L1 formats](l1-formats.md).

## L1 `lunarlight-version` (Rust + TS)

- `version` reads and orders SemVer, Composer, PEP 440 and image tags,
  each in the `Scheme` its source writes. Versions of two schemes, and
  tags that are not versions, are untellable rather than guessed. `Step`
  names the part that moved between two. A version is read within
  `Limits`, 256 bytes by default, and a number past what the scheme's own
  readers hold is refused. A tag is at most `MOST_TAG_BYTES` (128)
  characters of ASCII, as the registry grammar writes it, public so a
  caller's own refusal names the same bound. Vectors under
  `vectors/version/`.
- Two builds of one release are untellable, unless the caller names the
  form of their tags: `against_by` with the `TagForm` `{version}-ls{build}`
  puts `4.0.15-ls123` before `4.0.15-ls124`. `{version}` is numbers joined
  by dots and `{build}` one number, each as often as the tags hold one,
  ordered from the left, and the rest of a form is itself:
  `release-{version}`, `{version}_v{version}-ls{build}`.
- A tag not of the form, and a release's own beside a build, stand as they
  do without one. `step_by` names the number of the first `{version}` that
  moved, and is `build` for one of any other placeholder.
- A form is refused as `too_long` past 128 bytes, `syntax` where it holds a
  character no tag has, `ambiguous` where nothing says where a number ends,
  as in `{version}.{build}`, or
  `no_version`, as `ls{build}` is, the form of a suffix and of no tag. A tag
  of builds alone is `b{version}`.
- `Bump::read` reads what a dependency bot's pull request proposes from
  its title: the package, the version it goes from where the title says,
  and the one it goes to. It reads Dependabot's `Bump x from a to b` and
  `Update x requirement from a to b`, Renovate's `Update dependency x to
  v2` and `Pin dependency x to 1.2.3`, Snyk's `Upgrade` and `Security
  upgrade`, and the `Update` and `Pin` forms of pyup, Scala Steward and
  Depfu, after tags in brackets, a conventional commit's type and a
  gitmoji, and before a bot's suffix (a space, then `in …`, `(…)`, `[…]`
  or `- …`), keywords in either case. A Renovate manager's topic words
  (`Rust crate`, `module`, `action`, `Docker tag`, `digest`, …) are left out of
  the package, so one package is one whichever bot names it. A title that
  is no bot's is `None`, never an error: a group or a list of packages, a
  version with no digit or, outside a requirement, with a space, and a
  title past `MOST_TITLE_BYTES`, 1024. A `v` before a digit is left off a
  version. `Bump::step` reads the two versions in a scheme the caller
  names, and `Bump::size` reads them as one to three numbers joined by
  dots, for a caller that does not know the scheme: the first of the
  major, the minor and the patch that moved, a missing number read as
  zero, `same` where none did, and nothing for a pre-release, a
  requirement or a fourth number.
- A `BumpPattern` is what a program's configuration writes for a bot
  `Bump::read` does not know: `{package}`, `{from}` and `{to}` for what
  they name, `*` for any run, and every other character for itself, ASCII
  letters in either case. It reads a whole title into the same `Bump`,
  each part from the first taking the shortest run that lets the rest
  match, a version the whole run up to white space with a `v` before a
  digit left off; `to` is `None` where the pattern names no `{to}`. It
  is matched as a `glob` over a name, the package a `?` and the `*` after
  it and each version a word, title and pattern lower-cased as ASCII, so
  its time is the pattern's length times the title's, however many `*`
  it holds. A pattern past
  `MOST_PATTERN_BYTES`, 1024, is refused as `too_long`; then one that
  leaves a `{` open as `unclosed`, names another placeholder as
  `unknown`, names one twice as `repeated` or names no `{package}` as
  `no_package`, each a `PatternError`. `Bump::read_with` reads a title by
  a configuration's patterns first and by the bots' forms after them.
- `Bumps::read` reads every package a dependency bot's commit message
  bumps, from its text (``Updates `x` from a to b``, `Bumps [x](…) from a
  to b.`) and from the `updated-dependencies:` block Dependabot appends,
  whose `dependency-type`, `update-type` and `dependency-group` it keeps. The
  subject must be a bot's too: a title `Bump::read` reads, a group's title
  (`Bump the x group … with N updates`), or the packages the body names
  and no other. One alone (`Bump x`, a group of one update) is read only
  where the text and the block both name it. `declared` keeps the greatest
  N of the title and of the body's `Bumps the x group with N updates`
  lines.
- Each update says its `Evidence`: the text alone, where the block names
  no version of it (its other fields kept where it names the package), the
  block alone (no version it goes from, and none it goes to where the
  block says none that reads), both, or both with different versions,
  where the text's stand. `Update::semver_step` reads the block's
  `update-type` as `Step::Major`, `Minor` or `Patch`.
- Every block a message holds is read, as the few lines Dependabot writes,
  never as YAML. A package name, from a title, the text or the block, is
  one word with no comma. A message past `MOST_MESSAGE_BYTES`, 262144, is
  `None`, as is any that is no bot's or of which nothing is kept; no more
  than `MOST_UPDATES`, 256, are kept.
- Nothing is left out without saying so, as a rule that judges every
  package a bot bumps would judge a group by the rest. A title the text
  does not say is an update of its own, after the text's. A sentence of
  the text whose versions do not read keeps its package with none, beside
  anything else that names it. A block no `...` closes ends at the first
  line that is none of its, which is read as text, and an indented list
  is read as entries. `Bumps::left_out` counts what names a package
  `updates` does not hold (no name, one that is no package's, a second
  name in an entry, a name outside every entry or every block, one only a
  group's line, its table or a sentence cut short names, any past
  `MOST_UPDATES`), and `Bumps::complete` is false where any is or
  `declared` is more than there are packages kept, each
  name once as Dependabot counts them, in any case and with `-`, `_` and
  `.` alike, its count held to `u32::MAX`. The TypeScript package carries
  `readBump`, `readBumps`, `bumpsComplete`, `semverStep`, `BumpPattern`
  and `bumpSize` and answers
  `vectors/version/bump/`, `message/` and `pattern/`; the rest of the
  crate is Rust's.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments. The name of a placeholder nobody knows is
  private in it.

## L1 `lunarlight-ident`

- The standard identifiers a business is given or asked for, each read by
  its issuer's rule and written in one normal form, so that two spellings
  of one number are one value. Each reader passes over the spaces (no-break
  and thin ones too), hyphens and dots written between groups, reads
  letters in either case, and refuses any other character and text longer
  than `MOST_BYTES`. A refusal is an `Error` of a `Scheme` and a `Kind`,
  and holds none of the text, as a VAT or phone number is a person's data.
- `Gtin`: 8, 12, 13 or 14 digits by GS1's check digit, kept at their own
  length, and given at the 14 GS1 keeps them in. `restricted` tells a
  number GS1 keeps out of open trade from its prefix at the length it is
  read at: `02` and `20` to `29` within a region, `04` within a company,
  and a GTIN-8's `0` and `2` within a company. A GTIN-12 is a GTIN-13
  after a zero, and a GTIN-14 is read by what follows its indicator.
- `Iban`: a country's code, two check digits and an account, each
  country's length by SWIFT's IBAN Registry (`IBAN_LENGTHS`), and MOD
  97-10 by ISO 7064; check digits of `00`, `01` and `99`, which the
  standard never gives, are refused. Written as one string, or printed in
  groups of four.
- `Vat`: a number of a member state, or of Northern Ireland as `XI`, by
  that state's own check. Greece's prefix is `EL` and its ISO 3166 code is
  `GR`: a number written with `GR` is read and written with `EL`, and
  `Country` gives both. A Dutch number holds to either of its two checks,
  the 11-test of a business's number or the MOD 97-10 of a sole trader's,
  with `NL` before it. Belgium's nine digits and Greece's eight are
  written with the leading zero the standard form has. `Vat::read_in`
  reads a number of a country an address names, with its prefix or
  without.
- `Kvk`: the eight digits of a number of the Dutch Chamber of Commerce,
  with no check digit, a leading zero kept.
- `Postcode`: a Dutch postcode, four digits not starting with `0` and two
  letters other than `SA`, `SD` and `SS`, written `1234 AB`.
- `Phone`: E.164's international form, `+` and 7 to 15 digits, its
  calling code not starting with `0`. A number written for its own country
  is read under a `Dialling`, the country's calling code, trunk prefix and
  exit prefix, which the caller gives; a trunk digit in brackets after the
  code, as in `+31 (0)6 1234 5678`, is left out. Without a table of each
  country's numbering plan it cannot tell where the calling code ends,
  whether a number is given out, or whether it reaches a mobile, and
  claims none of them. `dialled_from` gives the digits dialled for it from
  a country.
- `eleven_test` and `mod_97_10`: the 11-test of nine digits and ISO
  7064's MOD 97-10 of digits and capitals, each the sum alone, for a
  caller that checks a value of its own by one, as `redact` does of what
  it finds.
- `email`: the grammar of an email address's local part that `schema`,
  `mail` and `prose` each read an address by: `ATEXT`, `dot_atom` with
  ASCII alone or with the characters beyond ASCII RFC 6532 adds, and
  `hides`, the format characters that hide or reorder text (`HIDDEN`),
  which no local part holds. Each reader keeps its own domain and
  bounds; `schema` keeps RFC 5321's quoted form and address literals.
- The error explains itself behind `problem`. Vectors under
  `vectors/ident/`, which the TypeScript package answers too.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L1 `lunarlight-url` (Rust + TS)

- A URL read as the WHATWG URL Standard reads one, state for state, so
  that a service judges a URL by the reading a browser, a Worker's
  `fetch` and Node send it by. `Url::parse` reads a URL on its own and
  `Url::join` against a base; a text that is no URL is refused as an
  `Error` of one kind (`no_base`, `host_missing`, `empty_host`,
  `forbidden_code_point`, `ipv4`, `ipv6`, `domain`, `port`) that quotes
  nothing of it. `SPECIAL_SCHEMES` lists the six special schemes and
  their default ports, which `default_port` reads, and which the
  crate's `tables.json` writes for the TypeScript package.
- `Host` is a domain, an IPv4 address, an IPv6 address, an opaque host
  or the empty host. A special URL's host is percent-decoded and read
  through `idna`'s UTS #46 as a browser reads it (`Options::new()`); a
  host of ASCII alone is lowered in case and read by nothing else, as
  the standard reads one. A name whose last label is a number is an IPv4
  address in any of the forms a browser takes, hexadecimal and octal
  parts and fewer than four parts among them, and refused where it is
  none. An IPv6 address is written with its first longest run of two or
  more zero pieces as `::`. `Host::parse` and `Host::parse_opaque` read
  a host alone.
- Each part is a run of the one text the URL is: `Position` names the
  places between the parts, and `slice` takes the text between two,
  refused where the run holds the login. `scheme`, `host`, `port`,
  `path`, `path_segments`, `query` and `fragment` read the parts, an
  empty query or fragment told apart from none, and `origin` is the
  scheme, host and port a browser keeps apart, or opaque.
- A URL's login may be a credential, as `https://<token>@host/` holds
  one: the parsed password is a `Secret`. A URL's `Debug` and `Display`
  write the whole login as `[REDACTED]`, and the query, a fragment of
  parameters and a key in the path, by
  `withheld::without_credentials`. The login is read by
  `expose_href`, `expose_slice` and `Userinfo`'s `expose_username` and
  `expose_password` alone, and `Userinfo`'s own `Debug` and `Display`
  redact it as well. `problem` explains the error behind its `problem`
  feature.
- A URL's setters are not written: a URL is read whole and joined, and a
  part is changed by writing the text again.
- Vectors under `vectors/url/`: `wpt/parse/` and `wpt/host/`, the
  web-platform-tests' `urltestdata.json`, `toascii.json` and
  `IdnaTestV2.json` converted by `wpt/convert.py` at a pinned commit
  under their BSD-3 licence, `parse/`, texts those ask nothing of,
  `shown/`, a URL as its `Display` writes it,
  `slice/`, the runs between two places, and `origin/`, which two URLs are
  of one origin. The TypeScript package `@nightworksio/lunarlight-url`
  carries the crate's parser, state for state, with `Position`, `Origin`
  and the error's kinds, and answers every one of the same vectors; it
  reads a host past ASCII through the `idna` package's `toAscii`.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.
