# Lunarlight — TODO, P9: new components and modules (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. The boxes are
found by number, as `grep -rn 'P9.12' TODO.md .docs/todo` finds them.

Each item earns its place by P8's rule. A translation tool that builds on
Lunarlight asks for the first six in the order of its milestones, and they
are taken in that order; the shared helpers after them are taken as agents
free up, side by side where their files are disjoint. A new crate's row in
the architecture table lands with the crate.

- [x] **P9.1 Placeholders in every catalog syntax.** (agent:
      `lunarlight-extractor`, M) A module of `messageformat` (L2), Rust
      only, for a translation tool: a message read as its text and its
      placeholders, each with its syntax and its bytes, for ICU and MF2
      through the parser `messageformat` has, Laravel's `:name`,
      Mustache's `{{name}}`, i18next's `{{name}}` and `$t(key)`,
      vue-i18n's `{name}` and `@:key`, printf's `%s` and `%1$s`, Android's
      `%1$s`, Apple's `%@`, `%lld` and `%#@name@`, Python's `%` operator
      (`%(name)s`) and its `str.format` (`{name}`), so that a check holds a translation's
      placeholders to its source's as a multiset. The owner's choices:
      three copies in one project earn it a place because they build on
      `messageformat`, and it is Rust only until another language asks;
      `compare` counts placeholders as a multiset and reports a different
      count as `other_count`; printf reads `50% off` as C does (`% o`); a
      message that does not parse as ICU or MF2 is refused with the
      parser's error; an unterminated form is refused, and a stray `@` in
      vue-i18n is text; Android's syntax is read as aapt2 reads it; and
      printf's argument holes and whether a size fits its conversion are
      left to a catalog linter. Symfony's `%name%`, i18next's own
      delimiters, Handlebars' `\{{` and `{{~`, vue-i18n's `@:(key)` and
      Unicode digits as Python positions are added when someone asks.
      The hard part: printf's grammar (positions, flags, `%%`), Laravel's
      `:name` beside a colon in prose, and each placeholder's bytes exact,
      so that a writer can put it back.
- [x] **P9.2 `llm`: requests to language models that answer to a JSON
      schema.** (agent: `lunarlight-extractor`, M) A new L2 component,
      Rust only and sans-IO, for a translation tool: a request that asks a model
      for an answer within a JSON schema, as a value over `http` with its
      key a `Secret`, for Anthropic's Messages, OpenAI's Responses, the
      chat completions that compatible servers speak, Gemini and Bedrock's
      Converse; and each answer read within a cap as an answer, a refusal,
      a cut-off, an error status or a body that cannot be read, with the
      usage the service counted. Prompts, batching and what the answer
      means stay with the caller; its shape is checked here against the
      schema, since not every provider's strict mode holds. The owner's
      choices: two projects ask for it, so it is taken; a temperature a
      provider's API version refuses is refused as `unsupported`, never
      dropped. The hard part: each vendor's own dialect
      of JSON Schema (a strict mode that refuses some keywords, limits on
      `$ref`), API versions in headers, a model id that is never a
      default, a body that may echo the prompt so that a failure quotes it
      withheld, and Bedrock's signature, which is `aws`'s, in the same
      layer, so the caller signs that request.
- [x] **P9.3 Files on a branch, a store in one, and CI state.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, L) For a translation
      tool. `forge` (L2) gains branch file writes for GitHub,
      GitLab and Forgejo as sans-IO requests: a file read with its blob
      sha, and written or replaced naming the sha it replaces, which is
      the compare-and-set. Built with it, the CI state that
      `lunarlight-check` also wants: a commit's checks, the checks a
      branch requires, and a pull request's comment found by a hidden
      marker and kept up to date. The PHP and TS packages of `forge` carry
      all of it. A new L3 adapter, `store-forge`, Rust only, keeps the
      `Kv` port in a branch over those requests and passes
      `kv_conformance()`. The owner's choices: one adapter for the three
      forges, and the CI-state reads in the same package; each stored
      file carries, beside its value, a write stamp no earlier value had
      (a count or a random id), and the adapter's compare-and-set
      compares stamps, not blob shas. Done when, beside the rest, SPEC's
      L3 sentence that a git branch is no backend says that a branch is
      one on that condition. The hard part: a blob sha is the hash of
      the content, so a value written back carries the sha it had
      before, which is why the stamp is needed; GitLab compares by the
      last commit id, not by a blob sha; a tree listing is cut short;
      and a branch's required checks come from rulesets and from classic
      protection, which overlap.
      Confirmed (2026-12-09): a 400 on a GitLab or Forgejo write reads as
      a conflict, and `store-forge` checks the branch is there before it
      writes; GitHub's several-file commits write each file as 100644;
      a sticky comment whose marker is not found within the listing
      limits is posted anew.
      `store-forge` retries a refused write at once, at most five times,
      and escapes every byte of a key but `a-z 0-9 - _`, capitals
      included, so a checkout is right on any file system.
- [x] **P9.4 `token`: short signed tokens.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L2
      component with PHP and TS twins, for a translation tool, and four other
      projects in three languages: a magic link, an invite or a consent value as a
      short versioned token that carries a key id, a purpose and an
      expiry, read back against a list of keys; a token spent once through
      the caller's store, for which the component hands out the id and the
      compare-and-set and does no I/O; and a token its owner keeps only as
      `sha256:` and the hex of its digest, compared in constant time. The
      owner's choices: its own format, signed with HMAC-SHA-256 by default
      and Ed25519 as an option through `crypto`'s ports; tokens stored only
      as `sha256:` hashes; and `crypto::jws` stays for interop. The hard
      part: rotation by key id, clock skew at the expiry, a spend-once that
      is one compare-and-set and not a read and then a write, which lets
      two claims race, and the token itself a `Secret` that never prints.
      Confirmed (2026-12-09): the form is plain URL-safe text parts
      (key id, purpose, issued, expires, nonce, subject, signature), the
      key deciding the algorithm, behind a versioned prefix a secret
      scanner can spot, which `redact` recognises in every language.
- [x] **P9.5 `mail` through HTTP APIs.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A `vendors` module of `mail` (L2), as
      `oauth` has one, with a TS twin, since a Worker sends through an API
      and not through SMTP; for a translation tool: a message written once and
      handed to Postmark, Resend, Mailgun or Microsoft Graph as a request
      value, and to SES as raw MIME, with each answer read as sent,
      refused, or to be tried again. The owner's choices: three projects
      ask for it, so it is taken, and SES takes the raw message. The hard
      part: SES's signature is `aws`'s, in the same layer, so the caller
      signs that request; Graph takes an OAuth token the caller passes in;
      each vendor caps recipients and size in its own way; and an API key
      is a secret.
- [x] **P9.6 What a language is called and how it is written.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) For a translation
      tool, in `locale` (L1) and `messageformat` (L2), each with its PHP
      and TS twins: a language's names from CLDR, its writing direction,
      whether a code is ISO 639-1, and the code a name is of; and sample
      numbers for each plural category of a language, from CLDR's
      `@integer` and `@decimal` samples, for an editor that shows one
      field per category. The owner's choice: which names are carried is
      not fixed in advance; the box's agent proposes the data set, with
      its size against the packages' budgets, and the owner confirms it
      before it is built. Confirmed (2026-12-09): each of the 668 keys
      CLDR names in English (`en-GB`, `pt-BR`, `zh-Hant` among them) with
      its English name and its own name, written as CLDR writes them; a
      name is matched without case or accents through a folding table
      the generator writes; direction lives in `locale` alone, and
      `messageformat` asks it; plural samples are CLDR's entries as first
      and last values, at most 8 per category and kind, with a flag when
      CLDR's list goes on; no twin asks the platform for a name. The hard part: the size of the data in the module and in
      the PHP package, since names in every language are large; the
      direction comes from the script, which the likely subtags give; and
      the deprecated two-letter codes (`iw`, `in`, `ji`, `jw`, `mo`) are
      not ISO 639-1 codes.
- [x] **P9.7 VAPID and `webpush`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) VAPID (RFC 8292) in `crypto` (L1): the
      token signed with ES256 through `Signer`, its `aud` the endpoint's
      origin, an expiry within 24 hours and a `sub` that is a `mailto:` or
      an `https:` address, and the `vapid t=…, k=…` value. A new L2
      `webpush`, with PHP and TS twins, builds the whole send request (the
      body sealed by `PushSealer`, the VAPID header, `TTL`, `Urgency` and
      `Topic`) and reads the push service's answer as gone (404, 410), too
      large (413) or rate-limited (429). The owner's choice: the send
      request is a component, so that no caller builds half of it. The
      hard part: an ECDSA signature is random, so the vectors verify one
      rather than compare its bytes; Apple refuses a `sub` of any other
      form; and the private key never prints.
      Confirmed (2026-12-09): which push hosts to trust is the caller's,
      through `Endpoint::host`; any 2xx answer is created; TypeScript's
      `HttpRequest` body takes bytes, so a push request is an
      `HttpRequest` in every language.
- [ ] **P9.8 `crawl`: robots.txt and sitemaps.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L2
      component with PHP and TS twins: robots.txt (RFC 9309) read within
      bounds, whether an agent may fetch a path, its crawl delay, and the
      answer's status read as the RFC says (a 4xx allows everything, a
      5xx nothing); sitemaps and sitemap indexes read through `xml` and
      written. The hard part: the copies disagree on which group applies
      (the RFC's one named group, or Google's merge of them) and on `$`
      and wildcards, and a hostile file is matched within a bound of work.
      Decided (2026-12-13): the RFC's one named group is the default
      (groups that name the same agent merge), and Google's merge with
      `*` is an opt-in; the longest match wins and allow wins a tie; a 429
      reads as unreachable, like a 5xx, so it disallows everything; with
      several crawl delays the largest holds. The matcher keeps one
      backtrack point, so a rule costs at most its length times the
      path's, under caps on rules, rule length, wildcards, path length and
      steps (a spent budget disallows). Copies to read: three robots.txt
      readers (one merges groups as Google does and ignores `$`, one
      holds the one-backtrack matcher and good test cases, one reads the
      RFC's group but builds an unbounded pattern), a sitemap writer and
      two sitemap readers that use patterns rather than XML.
- [ ] **P9.9 `jsonld`: JSON-LD in HTML.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A new L2 component with PHP and TS
      twins: JSON-LD script blocks found through `xml`'s HTML reader
      within bounds, a broken one skipped, `@graph` and arrays flattened,
      `@type` matched whether it is a string, an array or a full IRI,
      nodes walked to a depth cap, and ISO 8601 durations read and
      written; and a writer that escapes `<`, so that the data cannot
      close its element. A typed record, such as a recipe or a product,
      stays with the caller. The hard part: the copies cap the depth
      differently or not at all, and one compares `@type` to a string and
      misses every array.
      Decided (2026-12-13): a block ends where a browser ends it, at the
      first `</script`, read through `xml`'s HTML reader, so a block that
      a `</script` in a string breaks is skipped; a block's text has its
      HTML entities decoded and raw CR, LF and tab inside its strings are
      taken, as the copies do. Found: one copy caps depth at 6, walks into
      nested property values such as `mainEntity` and matches `@type` as a
      string or an array; one has no cap and flattens only arrays and
      `@graph`; one takes only a top-level object whose `@type` is exactly
      one name; none reads a full IRI; one reads only `PT#H#M#S` durations
      and drops the seconds.
- [ ] **P9.10 `ident`: standard identifiers.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L1
      component with PHP and TS twins: GTIN with GS1's restricted
      prefixes, IBAN by mod 97, EU VAT numbers by each country's check,
      KvK numbers, Dutch postcodes and E.164 phone numbers (with the
      `(0)` trunk digit), each checked and written in its normal form.
      The hard part: Greece is `EL` in a VAT number and `GR` in ISO 3166,
      a Dutch VAT number has two checksums, and a phone number is read
      without per-country metadata tables.
- [x] **P9.11 A circuit breaker.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) `backoff` (L0) gains `Breaker`, with its
      PHP and TS twins: a plain value a store can hold, which admits a
      request at a time and settles with its outcome, pauses for a
      `Backoff`'s waits, counts a failing target once and opens at once
      on a 429; `pace` (L3) wraps any `Http` in one. The hard part: which
      answers count as failures, and a breaker shared across isolates
      lives in the caller's store.
      Confirmed (2026-12-09): a 5xx other than `501`, `408`, a timeout and
      no connection are failures; every other answer closes the breaker,
      a late success included; a `429`, a `403` that `http` reads as a
      rate limit and a body a `Hint` reads as one open it at once, for the
      wait named held to the pause's longest. A trial holds the half-open
      breaker for a lease that runs out where it never settles; a late
      failure while open is passed over, and a late `429` extends the
      pause; a failing trial on the last counted target hands the trial
      on. The target is kept as its 32-bit FNV-1a hash. `Trip::STANDARD`
      opens after 5 failures, pauses 30 s doubling to 30 min, jittered,
      with a trial lease of a minute. In `pace` a store that cannot be
      read or written refuses every request, as a refusal of its own.
- [x] **P9.12 `units`: byte sizes.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, S) A new L0 component with PHP and TS twins:
      sizes read and written in decimal (`GB`) and binary (`GiB`) units,
      each by its own name. The hard part: a copy that divides by 1024
      and still writes `GB` shows 1.5 GB as 1.4 GB, and the rounding is
      the same in every language. The owner's choices: a size is at most
      2⁶³ − 1 bytes in every language, the most PHP's integer holds;
      a size read is rounded to the nearest byte, a half up, as a size
      written is; and `units` may name `named`, in its own layer (SPEC
      2.2's sixth edge), so `Unit` is a `named!` set.
- [x] **P9.13 `csv`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, S) A new L1 component with PHP and TS twins,
      in L1 so that it reads its bytes through `lines`: `statement`'s CSV
      reader made public (the delimiter found, a byte order mark, caps),
      which `statement` then reads through, and a writer that guards a
      cell a spreadsheet would run as a formula. The owner's choice: a
      cell whose formula sign comes after leading spaces, tabs or line
      ends is guarded too, since a spreadsheet skips them before it reads
      a formula, as OWASP advises; a cell that is wholly a plain decimal
      number (an optional sign, digits, and optionally a `.` and digits,
      no exponent, no space) is not guarded, so `-5` and `+5.5` stay
      numbers and `-5e3`, `- 5` and `-5+1` are guarded; the full-width
      signs `＝`, `＋`, `－` and `＠` are guarded too; `statement` reads
      UTF-16 by its byte order mark in every line-based format, through
      `csv`; and neither Excel's `sep=` line nor the refusal of a zipped
      spreadsheet is read. The hard part: every sign a
      spreadsheet starts a formula with, and a guard that a reader of the
      file can take off again.
- [x] **P9.14 A digest of parts, and buckets.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S) In `crypto`
      (L1), with its PHP and TS twins: one SHA-256 of a named domain tag
      and a list of parts, each framed so that no two lists give the same
      bytes, written as hex, whole or half; `doctor`'s fingerprint, which
      Lunarlight writes three times, in Rust, PHP and TS, is taken from it
      in place of its own. Beside it, a stable bucket for a subject in an
      experiment, and a percentage rollout, with no modulo bias. The hard
      part: a stored fingerprint cannot change, so each framing in use
      (netstrings, as `doctor` writes them, and a length as a `u64` in
      either byte order) is a named option, and `doctor`'s answers stay
      as they are.
- [x] **P9.15 `registry`: package-registry readers.** (agent:
      `lunarlight-extractor`, L) A new L2 component, Rust only, on `http`
      and `version`: requests for npm, crates.io, Packagist (`composer/2.0`,
      minified), PyPI's simple API (PEP 503 and 691) and Docker Hub, and
      each answer read within bounds into the newest versions; an OCI
      registry's `_catalog`, with its paging, goes into `oci`. The owner's
      choice: two projects ask for it, so it is taken. The hard part:
      Packagist's `~dev` and `__unset` expansion, crates.io's required
      `User-Agent`, Docker Hub's token exchange, and answers of several
      MiB. Confirmed (2026-12-10), on the built crate: when two Docker
      Hub tags of one release cannot be ordered, `highest()` takes the
      one with no suffix; every crates.io API, mirrors and private
      registries too, needs the caller's agent; Packagist's expansion
      stays inside the crate; and `http` writes an HTTP Basic header
      once, for `mail`, `oauth`, `oci` and `registry` alike.
- [x] **P9.16 `chat`: chat-post payloads.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new
      component with a PHP twin, at L3, as `activitypub` is, because it
      builds on `markdown`'s chat profiles: the payload of a post to
      Slack (blocks), Discord and Teams within each vendor's limits, such
      as Slack's 150 characters for a title, 3000 for a section and 50
      blocks, and Discord's 2000 characters with mentions of nobody. The
      owner's choice: a second project, in another language, asks for it,
      so it is taken. Confirmed (2026-12-10): Matrix and Mastodon beside
      Slack, Discord and Teams, as a consumer already posts to all five;
      its PHP side comes through the extension (P4.0), with no pure-PHP
      package. The hard part: the vendors change their limits, a limit
      counts characters or UTF-16 units, and an incoming-webhook URL is a
      credential. Confirmed (2026-12-10), on the built crate: a post
      mentions users and roles now, written per vendor (Slack, Discord's
      users and roles, Matrix pills, Teams entities), and nobody unless it
      names them; a one-message mode cuts a post to one message ending in
      "…", beside the default that continues it in later messages; a post
      becomes at most 10 messages unless the caller sets another bound;
      Slack text keeps its `@` and `#` broken, so text from outside pings
      nobody; Slack is counted in code points until Slack refuses one;
      link buttons wait until someone asks; Teams through the Bot
      Framework and Discord forums stay out, as `chat` is payloads.
- [x] **P9.17 `lines`: text from bytes.** (agent: `lunarlight-extractor`,
      S) Rust only: bytes read as text with a byte order mark, as UTF-16
      in either byte order, or as Windows-1252 for old exports, which
      `xml` and `statement` then read through. The hard part: a lone
      surrogate is refused, not replaced, and a length bound counts the
      bytes before they are decoded.
- [x] **P9.18 `named`: did you mean.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, S) For a misspelt name, the nearest
      known one within an edit budget, or none, with PHP and TS packages
      for `named`, which a PHP project asks for. The hard part: the budget, counted in characters, not
      bytes; which of two equally near names wins; and case. The owner's
      choice: every refusal of an unknown name of a `named!` set, and of
      `lunarlight-check`, says the nearest known name within the
      standard budget, in all three languages, with its messages and
      vectors.
- [x] **P9.19 `forge`: webhook events in one model.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) Which forge
      and which event a delivery is, from its headers, and its push,
      release, pull-request and workflow-run payloads read into one model
      (the ref, before and after, the changed paths), in `forge` and its
      PHP and TS packages; verifying a delivery stays with `webhook`. The
      hard part: GitLab's "Push Hook" beside its "Tag Push Hook", Gitea's
      and Forgejo's headers both sent, and a commit list cut short (GitHub
      sends 20).
- [x] **P9.20 `ci`: the run's ID token, the cache and artifact services,
      and workflow files.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) In `ci` (L2): a request for the CI run's
      own OIDC ID token from what its environment holds (GitHub, GitLab's
      `id_tokens`, CircleCI, Azure), which a caller hands to `oauth`'s
      federated assertion, with PHP and TS twins; requests to GitHub
      Actions' cache and artifact services and the upload to the signed
      address they give, Rust only; and a workflow file read through
      `yaml`: its triggers, its jobs, each step's `uses:` with its
      reference grammar and whether it is pinned to a full commit sha,
      and its `permissions:`, with a PHP twin. The hard part: the cache and artifact
      services are undocumented and GitHub changes them, a token and a
      signed address are credentials, and a workflow file holds anchors
      and expressions that are read within bounds.
- [x] **P9.21 `ical`: iCalendar events.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A new L2 component with PHP and TS
      twins, at L2 because it builds on `schedule`'s calendar arithmetic:
      `.ics` events read within bounds and written, with `RRULE`
      recurrence expanded in a zone across daylight saving, UTC, `TZID`
      and all-day times, alarms and free or busy time. The hard part:
      lines folded at 75 octets of UTF-8, never inside a character; text
      escaped so that a value cannot start a property of its own; and a
      recurrence that is expanded within a bound of work.
      Confirmed (2026-12-10): `schedule`'s zone conversion takes a gap
      choice (the jump, or RFC 5545's shift by the gap's length) and its
      zone and calendar helpers are public in every language, so `ical`
      uses them; a `TZID` is the file's own `VTIMEZONE` where it defines
      the name, otherwise an IANA zone from the caller's lookup, and an
      unknown name is refused; the writer writes a `VTIMEZONE` from the
      zone database for the years its events span; all of RFC 5545's
      RRULE is expanded within a window, at most 10,000 occurrences and
      one 400-year cycle of dates examined, cut short rather than failing;
      a time that cannot be read refuses the file.
- [x] **P9.22 `webauthn`: passkeys on the server.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, L) A new L2
      component with PHP and TS twins, sans-IO on `crypto`'s ports: a
      registration and an assertion checked (the client data, the
      authenticator data, the public key in its COSE form, the sign
      counter and the challenge's lifetime), with every attestation
      format: `none`, `packed` (self and with a chain), `tpm`,
      `android-key`, `android-safetynet` while it is still issued,
      `apple` and `fido-u2f`, each X.509 chain checked to roots the
      caller gives. The owner's choices: what is accepted is the caller's
      to configure, with safe defaults, which the box's agent proposes
      for the owner to confirm (such as `none` accepted, user
      verification required, and a format the caller did not allow
      refused); and every format is held by vectors, the specification's
      own and samples from real authenticators among them. The hard part:
      it is security-heavy, since every check is one an attacker probes;
      CBOR and COSE are read within bounds; and the X.509 chains, with
      each format's own rules on its certificates, are the heaviest part
      of it.
      Confirmed (2026-12-10): the design's defaults (only `none` and
      `packed` self-attestation until the caller allows a format and gives
      its roots; user verification required; exact origins; a
      non-increasing counter and a chain that reaches no root refused,
      each with an opt-in; synced passkeys allowed); `android-safetynet`
      is not built and is refused as unsupported; ML-DSA is built with
      the rest, ES512 and Ed448 are not; L0 `cbor` is a component of its
      own and X.509 lives in `crypto`; all six phases, in order.
      Confirmed after phase 4 (2026-12-10): a frame of another origin is
      taken only where top origins are set; origins are matched exactly,
      related ones listed rather than checked against the id; the
      algorithms offered are Ed25519, ES256, ES384, RS256, PS256 and then
      ML-DSA-44, 65 and 87; `android-key` takes only a key the device's
      secure hardware attests, unless the caller opts in to keys in
      software; a chained format listed with no roots is refused when
      the relying party is built, unless the caller opts in; and real
      authenticators' samples come from py_webauthn (BSD-3) or
      SimpleWebAuthn (MIT), each with its licence beside it. Confirmed
      after phase 5: `crypto`'s certificate reader takes ECDSA written with
      a NULL parameter and a negative serial number, as real authenticators
      write them, and a strict setting refuses both; a basic-constraints
      default written out is still refused; a TPM statement signed with
      RS1 is taken wherever `tpm` is; a record says `certified` or
      `uncertified`; Apple's statement with an `alg` is refused; and TPM
      manufacturer ids are not checked. As built in phase 6, on the
      recommendations: a relying party reads certificates leniently, with
      no strict setting of its own; a serial number of zero is taken, and
      refused only where reading is strict; every statement of a compound
      attestation must hold, at most four of them; and its record keeps
      only `compound` and the strongest attestation given.
- [x] **P9.23 `ip`: address ranges, and special-use names.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S) A new L0
      component, `ip`, with PHP and TS twins and vectors every language
      answers: a CIDR range read and matched, and an address in its
      canonical form, with the host bits masked and an IPv6 address keyed
      by its `/64`, for rate limits and allow lists. It is at L0 because
      it needs no other component, only the addresses `core::net` has, so
      its error is a kind with no `problem` feature. `http`'s host checks
      and `egress`'s refusals use it in place of their own. Special-use
      host names stay in `http::HostName` (L1), which answers whether a
      name is one, by IANA's registry and `internal`, with `lan` and
      `localdomain` as a named extra set, in `http`'s PHP and TS packages
      too; `egress` refuses a special-use name by default. The owner's
      choice: ranges and canonical addresses are a component of their
      own, which `http` and `egress` use. The hard part: an IPv4 address
      written inside an IPv6 one, and IANA's registry, which grows.
      As built (2026-12-09): a range with host bits set is refused
      (`around` masks on purpose), a zone id is refused, an IPv4-mapped
      address matches as IPv4, and `egress` also refuses `lan` and
      `localdomain` by default. `http` takes no dependency on `ip`: its
      jar's and `Base`'s host tests are looser on purpose, so only
      `egress` reads addresses through it.
- [x] **P9.24 `redact`: more token shapes.** (agent:
      `lunarlight-extractor`, S) The shapes of Anthropic, OpenAI, Linear,
      npm, Shopify, SendGrid and Cloudflare keys, and an IBAN or a Dutch
      BSN as a shape whose checksum holds (mod 97, the 11-test), in the
      crate's tables, which the PHP and TS twins read. The hard part: each
      shape passes the must-not-match corpus, and a checksum keeps a
      number in prose from being taken for an IBAN or a BSN.
- [ ] **P9.25 `webhook`: a third wave of vendors.** (agent:
      `lunarlight-webhook`, S each) Plug&Pay, Booking Experts, WebinarGeek
      and Resos, each from the vendor's own documentation, with vectors,
      in every language, and each in `.docs/webhook-vendors.md`. The hard
      part: what each vendor signs (the body as sent, or with a timestamp)
      and how it writes the signature. A scheme that writes its signature
      as `sha256=` and a hex digest is in the tree, and ActiveCampaign is
      a vendor with no row, as its encoding is not documented.
- [x] **P9.26 `oci`: referrers.** (agent: `lunarlight-extractor`, S) The
      referrers API as request values and its answer read, with the
      `sha256-<hex>.sig` tag a registry without that API keeps a cosign
      signature under, read as the same thing. Values only; checking the
      signature stays with the caller. The hard part: a registry that
      answers the referrers API with a 404, and an index that is paged.
- [x] **P9.27 `config`: where an error is.** (agent:
      `lunarlight-extractor`, S) A config error names the line, the column
      and the key path it is at, in every format `config` reads, in the
      crate and its TS twin, with vectors; two consumers carry the same
      thing of their own today. Confirmed (2026-12-10): the key path is
      left out of the message and `Debug` by default, and a caller may
      ask for it there.
- [x] **P9.28 Connection ports.** (agent: `lunarlight-extractor`, M) A
      port for a TCP stream that is upgraded to TLS and one for a
      WebSocket, beside `http`'s, so `mail`'s SMTP session and `gateway`'s
      sessions run over a caller's connection, with a native adapter and a
      fake in `testkit`. Confirmed (2026-12-10), from the design in
      `.planning/internal/scratch/p9.28/DESIGN.md`: the ports are a new L1
      crate of their own with their own adapter crate, and the TLS setup
      `egress-reqwest` and `store-postgres` each write becomes one shared
      piece; `port!` gains a form for a connection (`Send`, `&mut self`),
      with ADR-0002 changed in place; `egress` checks every connection as
      it checks a request (its hosts, then the addresses a name resolves
      to, the connection held to them) and refuses to write a secret
      before TLS unless the dial allows cleartext; a policy that names a
      proxy tunnels connections through it with HTTP CONNECT; read waits
      are the drivers', by the caller's clock, and `mail`'s are RFC 5321's
      per stage; a TLS client certificate on the policy; a full WebSocket
      (text, binary, pings, close with a code); the drivers Rust only; the
      first `egress` vectors; and the Workers adapter as the last batch.
      Confirmed after the first batch: the ports are `lunarlight-socket`,
      which fails with `http`'s error; the shared native piece is
      `lunarlight-native`, TLS always and the system resolver behind a
      feature that `store-postgres` leaves off; the native adapter is
      `lunarlight-egress-tokio`; and the Workers adapter is a crate of its
      own beside it. Confirmed after the second batch: `native` is a host
      crate whose feature `policy` holds the policy's reading and the
      system resolver; `egress-tokio` takes a proxy under `Outward::Only`,
      as its tunnel goes to the checked address, while `egress-reqwest`
      still refuses it; a proxy is reached over TLS as well as in the
      clear; and `egress-tokio` frames WebSocket messages with a codec of
      its own that wipes what it held, so no secret stays in a buffer.
      Confirmed after that: a proxy's credentials are sent only to a proxy
      reached over TLS, by every egress adapter alike; the frames live in
      `socket` and the handshake in `egress-tokio`; and a frame a peer
      breaks reaches the caller as an error with its reason. As built in
      the third batch, on the recommendations: `QUIT` waits a minute, and
      `EHLO`, `STARTTLS`, TLS and `AUTH` five, as `MAIL` does; the wait for
      the greeting starts at the dial; Discord's driver pings a silent
      connection as Slack's does; and a place that cannot be dialled is
      `Unanswered`, its host not quoted. As built in the fourth batch, on
      the recommendations: `lunarlight-egress-workers` takes the Worker's
      `connect()` as a parameter, holds what waits to be received to the
      handshake's bound and closes with 1009 past it, and testkit's ping
      case asks only that a ping be answered where the host answers it
      itself.
- [x] **P9.29 `forge`: a GitHub App's installation token.** (agent:
      `lunarlight-extractor`, S) The app's JWT signed through `crypto`, the
      installation looked up, and its token asked for and read, sans-IO,
      the token a `Secret`, in the crate and its TS twin, with vectors.
- [x] **P9.30 `rand` without the system generator by default.**
      (agent: `lunarlight-extractor`, S) The system generator behind a
      feature of its own, so a crate that takes `Random` as a port pulls in
      no `getrandom`; every caller that wants it names the feature. A
      consumer's architecture rule keeps runtime code out of its core,
      which `getrandom` counts as.
- [x] **P9.31 `units`: durations and rates in words.** (agent:
      `lunarlight-extractor`, S) `250ms`, `45s`, `30m`, `12h`, `14d`, `2w`
      read and written in the largest whole unit, and a rate such as
      `5/min`, in the crate and its TS twin, with vectors; two consumers
      carry copies. As built (2026-12-10), on the recommendations while
      the owner was away: a rate is written with the same one-letter units
      as a duration, `5/m` as both consumers write it; `0s` is read, a
      fraction refused, and white space allowed between the parts.
- [x] **P9.32 `ip`: whether an address is public.** (agent:
      `lunarlight-extractor`, S) One answer, from IANA's registries, with a
      consumer's 61 addresses as vectors, in the crate and its TS twin;
      four consumers carry copies that disagree. As built (2026-12-10),
      on the recommendations while the owner was away: multicast, IPv6
      outside `2000::/3` and `3ff0::/12` are constants citing IANA's
      address-space registries, the rest of reserved unicast public; an
      IPv4-compatible IPv6 address is judged by its IPv4 address.
- [x] **P9.33 `version`: dependency-bot titles.** (agent:
      `lunarlight-extractor`, S) "Bump X from A to B" and the other bots'
      forms read into a package and its two versions, at L1, in the crate
      and its TS twin, with vectors.
- [x] **P9.34 A listing read back to where the last poll stopped.**
      (agent: `lunarlight-extractor`, M) Page stamps per item and a cursor
      holding validators (ETag, Last-Modified) and the ids seen, then stop,
      over `http`, which `forge`'s listings and `feed` both use, with
      vectors.
- [x] **P9.35 `aws`: Secrets Manager.** (agent: `lunarlight-extractor`, S)
      `GetSecretValue` as a request value, signed by SigV4, and its answer
      read into named values, each a `Secret`; Rust only.
- [ ] **P9.36 `forge`: GraphQL requests.** (agent: `lunarlight-extractor`,
      M) GitHub's and GitLab's GraphQL: an owner's repositories in one
      query, merge-queue entries, their paging and the rate-limit answers
      `pace` reads, sans-IO, with vectors.
- [ ] **P9.37 A Durable Object store from a Worker.** (agent:
      `lunarlight-extractor`, M) `store-durable-object` reached from a
      Worker through a stub made in each request, the `Sql` port on the
      Worker side.
- [x] **P9.38 AWS Lambda's HTTP payload 2.0.** (agent:
      `lunarlight-extractor`, S) A Function URL's or API Gateway v2's
      request and response values, cookies included; Rust only.
- [x] **P9.39 `store`: a value split over numbered keys.** (agent:
      `lunarlight-extractor`, S) For a key-value store whose values are
      small (Akamai EdgeKV): one value written over numbered keys and read
      back whole, with a conformance test.
- [ ] **P9.40 `config`: a TOML error with its place.** (agent:
      `lunarlight-extractor`, S) A TOML or serde error read into its line,
      column and key path, as `config`'s own errors are, for the
      consumers that turn them into those today, in the crate and its TS
      twin, with vectors; the path left out of the message unless the
      caller asks, as P9.27 has it. The agent asks the consumers what they
      read with first, and proposes the shape.
- [x] **P9.41 What a consumer's next swaps need from six components.**
      (agent: `lunarlight-extractor`, M, four batches: `crypto` and
      `webhook`, then `glob`, then `ci`, then `xml`, `markdown` and `feed`)
      The design is `.planning/internal/scratch/consumer-asks-s6/DESIGN.md`.
      Taken as the default: each of an ID token's eight time refusals a
      reason of its own, a `crit` header and an unfit key kinds of their
      own, a CI token request's secrets keeping their names, `&` escaped
      only before a reference CommonMark would decode, and `glob`'s
      `overlaps()` and `literal_characters()`. Beside a kept default:
      `glob`'s `segments(false)` and `strict(true)`, `Rules::screen` that
      checks a token's claims without keys, a token profile where `sub`
      and `iat` may be missing, a minimum RSA size that can only rise,
      public PEM and DER writers, `Asking::github` with no CI detection and
      its endpoint check kept, and `Entry::written_link()`. Refused, the
      consumer keeping its own way: several audiences with no `azp`, a
      lower RSA floor, a limit lifted with no bound, DER lengths not
      written shortest, HTML written as elements read as text, a token
      endpoint taken unchecked, audiences encoded as a form, a login in a
      signed URL, a results URL kept with its path, U+2065 kept, and
      summary escaping that lets autolinks through. Taken on the
      recommendations while the owner was away (2026-12-10), each open to
      change: a reversed class range under `strict` is an error; `glob`
      has a `Limits` whose pattern bound a caller raises; a token's times
      are read by value and a negative one refused. As built, on the
      recommendations: the PHP extension answers each new webhook kind as
      its own, with its timing (Q15.18); a refusal `crypto`
      adds later falls to `malformed`; claim patterns keep their fixed
      bound; and `screen` is the TS package's own code. So that the wasm
      module a Worker loads to redact and verify keeps its budget, the ID
      token check is a part of its own in the wasm builds (the owner away,
      on the recommendation), always in release builds and in PHP, and
      the TS package checks a token itself where the part is left out.
- [x] **P9.42 `version`: a dependency bot's commit message.** (agent:
      `lunarlight-extractor`, S) Dependabot's commit message read into
      the packages it bumps, from and to, beside P9.33's titles, in the
      crate and its TS twin, with vectors; a consumer reads it today.
- [x] **P9.43 `webauthn`: Android keys checked against Google's
      revocation list.** (agent: `lunarlight-extractor`, S) The caller
      hands the status list in as it hands roots, and a key whose
      certificate it revokes is refused, in the crate and its TS twin,
      with vectors.
- [x] **P9.44 What a consumer's full move needs next.** (agent:
      `lunarlight-extractor`, M, then `lunarlight-bindings` for the
      twins) Asked 2026-12-11 by a consumer that moves onto every
      component in its next minor release:
      - `http`'s `Link` read leniently on request: one malformed link
        in a field is passed over, and the others are read, beside the
        strict reading that refuses the field, in the crate and its TS
        twin, with vectors.
      - A private key's PKCS#8 PEM written through `crypto`: `pem::armour`
        refuses private labels, so a key a caller generated has no
        writer. The PEM is a `Secret` the caller exposes to write
        (AGENTS.md rule 3), from `PrivateKey` or a private armour path.
      - `markdown`'s HTML reader behind a feature of its own that brings
        neither `toml` nor `lunarlight-yaml`, nor `markdown` where the
        HTML reader needs none of it, for a consumer that carries it in
        every build, wasm among them.
      - A `der::Tag` made from its one byte, public, as `Class::of`
        makes it inside the crate.
      Already so (2026-12-11, HEAD 2b08fbc1): `oauth`, `pace`, `token`,
      `store-forge`, `store-dynamodb` and `gateway` pull in no
      `getrandom` by default on any target; only an application naming
      `lunarlight-rand/system` (or `js`) does, and the generator comes
      through the `Random` port (P9.30).
- [x] **P9.45 Options a consumer's stores, pace and OAuth need.**
      (agent: `lunarlight-extractor`, L in parts) Asked 2026-12-11 by a
      consumer that moves onto them only where its tests hold, each as
      an opt-in option with the defaults unchanged:
      - SQL stores: an error keeps the driver's own message and its
        source chain; SQLite's syntax error its statement and offset,
        Postgres's the server's message beside the SQLSTATE. What is
        kept is structured, so a caller words it; a value a server
        echoes in its detail stays out of `Display`.
      - deno-kv: a versionstamp is asked about as the host gave it, and
        Deno's refusal of one it could not have given reads as "not
        held", so a host whose stamps are not ten bytes in hexadecimal
        is answered alike.
      - fastly-kv: a layout option (item names, how a stamp is made,
        the tombstone's value), so a store written in another layout
        reads as it was written; an error names the store.
      - dynamodb: none. The consumer takes the crate's own layout, so the
        layout and condition-model option built for its tables is taken
        out (owner, 2026-12-11; Q16.7).
      - pace: a `TimedOut` send retried where asked; a deadline read
        again before each attempt from a source the caller shares, and
        a send-once with no timer; `Retry-After` alone, without the
        rate-limit reset fields; `AtOnce` lends its inner client.
      - oauth: a form encoding of RFC 3986's unreserved characters
        (`%20`, `~` kept, `*` escaped) beside the WHATWG one; the
        grant's and refresh's field order a caller gives; `Held` keeps
        a `Secret` with its expiry; the answer's bound and
        `User-Agent` set by the caller; an assertion's claims written
        in the order given (with Q15.31's one claims builder).
      Not taken: d1 binding an integer past `EXACT_INTEGER` or reading a
      fraction as nothing, as D1 binds and answers JavaScript numbers
      and either loses a value without a word; a host without
      `prepare`/`batch`, which is not D1's binding and needs an adapter
      of its own. Nor a consumer's own wording of an error: the error
      holds what it is worded from.

- [x] **P9.46 A `Link` field read as it is written.** (agent:
      `lunarlight-extractor`, S, then `lunarlight-bindings` for the TS
      twin) Asked 2026-12-11 by a consumer that judges each target
      itself, so a bad `next` target reaches it to refuse in its own words
      rather than ending a listing unsaid. Beside `parse` (strict, the
      default) and `parse_lenient`, a third reading, opt-in (owner,
      2026-12-11): the field split at each comma outside a `<…>` target
      and outside a quoted string (backslash escapes within); a piece
      written as `<target>` and `;`-led parameters is a link, any other is
      passed over; the target as written, unchecked; parameters named in
      any case, only the first `rel` counted, `rel` a list split at white
      space and compared in any case; several field lines read in order.
      It keeps the 16 KiB and 64-link bound of the others (owner). With
      `Response`'s reading of it, the TS twin and vectors.

- [x] **P9.47 More a consumer's move needs.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-11, each opt-in with the
      defaults unchanged:
      - store-sqlite: a column refused for what it holds (neither an
        integer nor text, as a fraction) says so in `Said`, so a caller
        words it.
      - store-postgres: why a connection closed keeps the server's
        message and its cause, structured as `Said` is.
      - store-fastly-kv: `Stamps::Generation` made with no `Random` port,
        as a generation draws nothing.
      - pace: `Retry`'s decision over a plain view of the answer (status,
        headers, or how it went unanswered), for a caller that holds no
        `http` response.
      - http and the egress adapters: an answer longer than the request
        reads is a `Response` with no body, as the spec says, never
        `Broken`, which says the request may have been acted on unseen.
      Not taken: an oauth request that cannot fail for a grant written in
      constants. Its checks run when it is written, constants or not, so
      one that cannot fail would panic or skip them; the caller returns a
      `Result` (the consumer withdrew it). Nor store-deno-kv taking a
      host's own four-method wrapper: every host the consumer runs holds
      Deno's `Kv` object (`Deno.openKv`, and `openKv` of npm's
      `@deno/kv`), which the store takes, and a wrapper's check-and-set
      is atomic only as the wrapper makes it. A host with no such object
      would make it a port of its own.

- [x] **P9.48 Four more a consumer's move needs.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-12, each opt-in with the
      defaults unchanged:
      - oauth: `Held::current_at(Timestamp)`, whether a held token is
        current at a time the caller gives, with no clock port.
      - aws: the signature `Signer` writes is a secret with a name of its
        own, so a caller holds it by that name.
      - store-dynamodb: a store made with the run's nonce given, as
        fastly-kv's generations are made with no `Random`.
      - oauth: a preview of a grant's request with its secrets left
        empty, written as bytes of a type that is no `Request`, so no
        `Http` can send it; the request itself still refuses an empty
        secret.

- [x] **P9.49 Three more a consumer's move needs.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-12, each opt-in with the
      defaults unchanged:
      - aws: a preview of what `Signer` writes with every credential left
        empty, as oauth's `Grant::preview` is: bytes of a type that is no
        `Request`, so no `Http` can send it, while `Signer::new` still
        refuses an empty key id.
      - http: `Response::next_page_as_written(page)`, the next page read
        through `links_as_written`, so a malformed link is passed over
        rather than refusing the field, and a target it cannot take is
        handed back for the caller to word.
      - pace: `Retrying` takes a decision the caller supplies in place of
        `Retry`'s, so a caller with a rule of its own runs one decision
        over every sending.

- [x] **P9.50 Three more a consumer's move needs.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-12, each opt-in with the
      defaults unchanged:
      - store-postgres: the server's HINT is kept in `Said` beside its
        detail, and a connection that closed with nothing said, past both
        timeouts, says so in its reason.
      - store-postgres: an address that cannot be read is refused with a
        kind of its own, so a caller words it without reading the address.
      - http: a request `unsendable()` refuses is answered with an
        `UnansweredKind` of its own, not `Refused`, so it is not read as
        egress refusing a host; no `Retry` sends it again.

- [x] **P9.51 A silent close told by its kind.** (agent:
      `lunarlight-extractor`, S) Asked 2026-12-12, opt-in with the
      defaults unchanged: a postgres connection that closed with nothing
      said (silent past the statement and connect timeouts, or an idle
      health check unanswered) and could not be made again carries a
      typed marker of that, so a caller words the closing itself rather
      than reading the reason's text.

- [x] **P9.52 A Postgres store held to a narrower reading.** (agent:
      `lunarlight-extractor`, S) Asked 2026-12-12, each opt-in on
      store-postgres's `Options` with the defaults unchanged:
      - Integers and text alone: `int4` and `int8` read as `i64`, `text`
        and `varchar` as text, and every other column (`int2`, `bpchar`,
        `name` and `bytea` among them) refused as `Unreadable::Type` with
        `Said::column`, as rows are read, so before the commit and the
        transaction rolls back.
      - How long an answer is waited for, set by the caller apart from the
        statement and connect timeouts, as long as the caller likes; past
        it the connection is given up as a silent one is.
      A column of another type is refused as a row brings it, as the
      consumer's own reader did, so a query that answers no rows passes;
      the idle check stays within the connect timeout, being a probe and
      no answer.

- [x] **P9.53 Retrying with no clock.** (agent: `lunarlight-extractor`,
      S) Asked 2026-12-12. `Retrying` reads its clock only to hold a wait
      to a deadline, so a host that sets none hands it a clock it never
      reads. A constructor takes the client, a timer and the decision
      alone, and what it makes has no `until` or `until_read`, so a
      deadline cannot be set on it and the compiler says so. The
      TypeScript twin, where pace has one, does the same.

- [x] **P9.54 forge and feed poll through http's ReadBack.** (agent:
      `lunarlight-extractor`, M) forge's `List` and feed's reads take a
      `Cursor` and the most pages, read back through
      `lunarlight_http::poll::ReadBack`, and answer the next cursor and
      whether the read was cut, so every listing a service polls is read
      back by one rule. A `Cursor` is stored by its parts, with no serde.
- [x] **P9.55 A listing read whole, in whatever order it is listed.**
      (agent: `lunarlight-extractor`, S) Asked 2026-12-13. GitHub lists a
      repository's tags by name, so a tag made today can sit past the
      first page, behind tags the poll before had seen, and a first page
      that answers nothing changed proves nothing of it. `ReadBack::whole`
      reads up to the most pages whatever a page holds, asking with no
      validators, and finds by the ids seen what is fresh; the module doc
      says that a read stopped by a known id holds a listing ordered by
      time. `Cursor::knows` says that an item changed after the mark is
      new whatever its id, so a caller that announces an item once for
      each of its states keeps its own record of what it announced.
- [ ] **P9.56 `oci`: a session's credentials, and who answered.**
      (agent: `lunarlight-extractor`, M) Asked 2026-12-13. A token a
      session mints and a Link page's URL are named secrets, after the
      credential or as the registry's token, so a caller that refuses an
      unnamed secret can send them. A token is asked with the challenge's
      scope where the caller chooses it, and with no `Accept`. An error
      says which party answered: a token service's failure carries its
      origin, and a Basic challenge with no credentials is told from a
      refusal; a 401 with no challenge that can be read is handed back
      where the caller asks. A caller can choose not to fetch a new token
      on a 403. A realm that carries a login is refused, as a next page's
      is.
- [ ] **P9.57 `oci`: what a read follows and keeps.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-13. A blob redirect is
      followed to the registry's own origin with the credential, to a
      named blob origin without it, and answered as `Redirected(origin)`
      anywhere else; Docker Hub's blob origins are Cloudflare's and
      CloudFront's. `Fetched` keeps the answer's `Date`, and `Tags` and
      `Catalog` the first page's. `Limits::page_bytes` bounds a page, and
      a manifest's bound can be raised. A listing can be paged by `last=`
      alone, a Link saying only that there is more, and its first page
      can be read alone with a given `n`, for a probe. A manifest's
      entries that are not followed are read leniently: no
      `schemaVersion`, `mediaType` or `size` asked of them, and a digest
      not supported is no error.
- [ ] **P9.58 `oci`: names and bases.** (agent: `lunarlight-extractor`,
      S) Asked 2026-12-13. `Registry::under(base)` takes a registry whose
      base URL has a path. `repository_written` is public. `version`
      makes a tag's longest length public, for a refusal to name it.
- [ ] **P9.59 Postgres's silence, and validators a header can carry.**
      (agent: `lunarlight-extractor`, S) Asked 2026-12-13. A question
      that goes unanswered past the answer bound fails with
      `Closing::Silent { waited }`, as the reconnect after it does.
      `Request::conditional` sends only a validator a header can carry,
      as `Validators::of` keeps only those, so a cursor made again from a
      stored value never makes a request that cannot be sent.
- [ ] **P9.60 What a poll hands back with its items.** (agent:
      `lunarlight-extractor`, M) Asked 2026-12-13. feed's `Poll` hands
      back the feed's own fields, its title at least, and the first
      page's `Date`, beside what it found. forge's `Poll` can hand back
      every item the pages it read listed, each with whether it is fresh,
      for a caller that sorts them by its own record. A poll of GitLab's
      issues can ask for those that are not confidential alone.
- [ ] **P9.61 `config`: a key path's place in its file.** (agent:
      `lunarlight-extractor`, S) A program that refuses a setting after
      the reader took it, by a check of its own, names the setting by its
      key path, and the place it is written is found from that path, as
      a reader's refusal is found from its span, in the crate and its TS
      twin, with vectors.
- [ ] **P9.62 `redact` finds an IBAN through `ident`.** (agent:
      `lunarlight-extractor`, S) `redact` holds its own table of IBAN
      lengths and its own MOD 97, beside `ident`'s, a layer below it. It
      reads an IBAN through `ident`, in the crate and its TS twin, and
      the copy goes; the BSN's 11-test and the Dutch VAT number's are one
      weighted check, held once where both read it.
- [ ] **P9.63 A fuzz target for a phone number.** (agent:
      `lunarlight-extractor`, S) `ident`'s `Phone::read_in` walks a
      number's characters by hand. A fuzz target reads any bytes as one,
      and finds no panic and no answer past its bound.
- [ ] **P9.64 `forge`: the rest of a forge's REST.** (agent:
      `lunarlight-extractor`, L) Tags, milestones, deployments, packages,
      a workflow's runs started again, merge queues, Actions variables,
      security alerts, an owner's events and the issue events of a
      webhook, for GitHub, GitLab and Forgejo where each has them,
      sans-IO, in the crate and its TS twin, with vectors.
- [ ] **P9.65 `chat`: what a bot does besides posting.** (agent:
      `lunarlight-extractor`, M–L) A post edited, deleted, pinned and
      unpinned; a channel's history read back to find a marker; the
      commands and button presses a chat service sends in, each checked
      as `webhook` checks a delivery; and the Bot Framework's bot, in the
      crate and its TS twin, with vectors.
- [ ] **P9.66 `mail`: Gmail's API.** (agent: `lunarlight-extractor`, S)
      A message sent through Gmail's API beside the other vendors, in
      the crate and its TS twin, with vectors.
- [ ] **P9.67 `llm`: three more vendors.** (agent:
      `lunarlight-extractor`, M) TypeSafe, Workers AI and Spin's model
      calls beside Anthropic, OpenAI, Gemini and Bedrock, with vectors.
- [ ] **P9.68 `schedule`: weekly windows.** (agent:
      `lunarlight-extractor`, M) Quiet hours on chosen weekdays, a whole
      day at a weekend, and windows joined into one, across a change of
      offset, in the crate and its TS twin, with vectors.
- [ ] **P9.69 `oauth`: a device's grant and a token revoked.** (agent:
      `lunarlight-extractor`, S–M) RFC 8628's device authorization and
      RFC 7009's revocation, as requests and answers, in the crate and
      its TS twin, with vectors.
- [ ] **P9.70 `version`: the bump a pattern names.** (agent:
      `lunarlight-extractor`, S) A pattern a configuration writes for a
      bot's title, with `{package}`, `{from}` and `{to}` taken out of it,
      and the size of the bump, in the crate and its TS twin, with
      vectors.
- [ ] **P9.71 `crypto`: codecs, a key set written, and two backends.**
      (agent: `lunarlight-extractor`, M) Standard base64 and hex beside
      base64url; a `JwkSet` written as well as read; and backends on
      ring, on aws-lc-rs and on WebCrypto beside `crypto-rustcrypto`, each
      passing the same suite and vectors.
- [ ] **P9.72 `store-spin`: SQL.** (agent: `lunarlight-extractor`, S–M)
      Spin's SQLite reached through the `Sql` port beside its key-value
      store, with the conformance suite.
- [ ] **P9.73 Fastly's HTTP and Lambda's runtime.** (agent:
      `lunarlight-extractor`, M each) An `egress-fastly` adapter over
      dynamic backends, and an adapter that runs a handler under AWS
      Lambda's runtime API over P9.38's payload; each an adapter crate,
      never a dependency of a core crate.
- [ ] **P9.74 `schema`: JSON Schema.** (agent: `lunarlight-extractor`,
      L–XL) A document checked against a JSON Schema (2020-12), with the
      keyword set it takes stated and the rest refused, and the official
      test suite as vectors. A stated subset (`$ref` relative to its file,
      `oneOf` with `const`, nullable, `additionalProperties`) read into
      one type model: struct, tagged and untagged union, alias, optional,
      map, and a field left out told apart from one that is null. Two
      contracts compared as a value: what was added, removed or changed,
      and whether a change breaks a client. In the crate and its TS twin.
- [ ] **P9.75 `config`: TOML edited in place.** (agent:
      `lunarlight-extractor`, M) A key set, added or removed in a TOML
      file with every other byte kept, as `config` edits .env and INI
      files, in the crate and its TS twin, with vectors.
- [ ] **P9.76 git's config.** (agent: `lunarlight-extractor`, S) git's
      config format read: sections, subsections, includes left to the
      caller, a remote's URL and the user's identity, in a crate or
      `config`'s module, with vectors.
- [ ] **P9.77 `glob`: what each wildcard matched.** (agent:
      `lunarlight-extractor`, S–M) A match hands back what each `*` and
      `**` took, and a pattern can name a segment, such as `{locale}`,
      that a predicate the caller gives must accept, in the crate and its
      TS twin, with vectors.
- [ ] **P9.78 `json`: several edits on one document.** (agent:
      `lunarlight-extractor`, M) An editing session in which each edit
      sees the ones before it: a key set after one just added, a nested
      path made and then filled, with every other byte kept, in the
      crate and its TS twin, with vectors.
- [ ] **P9.79 `locale`: any spelling read.** (agent:
      `lunarlight-extractor`, S) A tag read from whichever spelling it is
      written in (`pt-BR`, `pt_BR`, `pt-rBR`, `b+pt+BR`) in one pass,
      telling which it was, in the crate and its TS twin, with vectors.
- [ ] **P9.80 `config`: a fix with each error.** (agent:
      `lunarlight-extractor`, S) Each of `config`'s TOML errors carries a
      short text that says how to put it right, beside its reason, in the
      crate and its TS twin, with vectors.
- [ ] **P9.81 `pace`: a budget in the caller's units.** (agent:
      `lunarlight-extractor`, S) A `Budget` counts in a unit the caller
      names (tokens, characters, requests, bytes), and a length is
      measured as a limit counts it (bytes, UTF-16 units, code points or
      graphemes), in the crate and its TS twin, with vectors.
- [ ] **P9.82 `crypto`: secrets sealed at rest.** (agent:
      `lunarlight-extractor`, S) ChaCha20-Poly1305 beside AES-GCM, for a
      value kept sealed on disk under a key and its own nonce, in every
      backend, with vectors.
- [ ] **P9.83 `crypto`: password hashes other programs read.** (agent:
      `lunarlight-extractor`, S–M) Argon2id and bcrypt in their PHC and
      modular-crypt strings, and Qt's PBKDF2-SHA512 form, made and
      checked, for a program that writes another program's configuration,
      in the crate and its TS twin, with vectors.
- [ ] **P9.84 `crypto`: certificates made.** (agent:
      `lunarlight-extractor`, M) A self-signed X.509 certificate made for
      names and addresses, and a PKCS#12 bundle of it and its key, beside
      the X.509 `crypto` reads, with vectors.
- [ ] **P9.85 `webauthn`: App Attest and a revoked Android key.**
      (agent: `lunarlight-extractor`, M) Apple's App Attest attestation
      and assertion, and Android key attestation's revocation status list
      read and applied, beside `android-key`, in the crate and its TS
      twin, with vectors.
- [ ] **P9.86 `http`: ranges.** (agent: `lunarlight-extractor`, S)
      `Range` and `Content-Range` read and written, and a 206 answer's
      part of a whole of known length, in the crate and its TS twin, with
      vectors.
- [ ] **P9.87 `http`: forwarded and hop-by-hop headers.** (agent:
      `lunarlight-extractor`, S) `Forwarded` and `X-Forwarded-For` read
      against the proxies a caller trusts, and the hop-by-hop headers a
      proxy drops, `Connection`'s list among them, in the crate and its TS
      twin, with vectors.
- [ ] **P9.88 `egress`: a CONNECT tunnel accepted.** (agent:
      `lunarlight-extractor`, S–M) An HTTP `CONNECT` request read,
      judged by the policy, and answered, sans-IO, with vectors.
- [ ] **P9.89 `http`: a local API's guard.** (agent:
      `lunarlight-extractor`, S) An inbound request's `Host` and `Origin`
      checked against the names a local API answers to, so a page that
      rebinds a name to it is refused, in the crate and its TS twin, with
      vectors.
- [ ] **P9.90 `http`: a session signed in again.** (agent:
      `lunarlight-extractor`, S–M) A flow that signs in, keeps the
      session's cookie or token, and signs in once more when a request is
      refused for it (a 401, or a 409 that hands a new session id), sans-IO
      over the cookie jar, in the crate and its TS twin, with vectors.
- [ ] **P9.91 JSON-RPC.** (agent: `lunarlight-extractor`, S) JSON-RPC
      2.0 and 1.0 requests, answers and errors, in a module of `json` or
      `http`, in the crate and its TS twin, with vectors.
- [ ] **P9.92 `chat`: ntfy and Gotify.** (agent: `lunarlight-extractor`,
      S) Their messages beside the other services', in the crate and its
      TS twin, with vectors.
- [ ] **P9.93 `codegen`: an API's clients written.** (agent:
      `lunarlight-extractor`, L) From P9.74's type model, the types of a
      client in Rust (serde), TypeScript, PHP (classes with phpstan types)
      and Python (dataclasses), by one generator, with a guard on a name
      that clashes with one the generator uses, the output paged into
      files, and every file it writes parsed back by the language's own
      grammar before it is kept.
- [ ] **P9.94 `http`: the `http` crate's types.** (agent:
      `lunarlight-extractor`, S) Behind a feature, a `Request` and a
      `Response` converted to and from the `http` crate's, so a server
      built on it hands them through, with no runtime.
- [ ] **P9.95 `mail`: vendors in turn.** (agent: `lunarlight-extractor`,
      S–M) A message sent through a list of vendors, the next tried when
      one refuses for a reason another may not, sans-IO, in the crate and
      its TS twin, with vectors.
- [ ] **P9.96 An inbound rate limit.** (agent: `lunarlight-extractor`, M)
      Token buckets, and limits chained, for requests coming in, kept
      through the `store` port beside `pace`'s outbound `Rate`, with a
      conformance suite and vectors.
- [ ] **P9.97 `store`: a lease for durable work.** (agent:
      `lunarlight-extractor`, M–L) A port for work that outlives a
      process: an atomic lease, its renewal and expiry, and the rules for
      taking up work whose lease ran out, with a conformance suite every
      backend that offers it passes; no engine.

Not now, each with what would change that:

- **An answer too large to read is not retried.** Asked 2026-12-12. A
  503's body past the caller's bound says nothing of whether the service
  recovers, so `Retry` keeps retrying it; a caller of that view says so
  in a `Decision` of its own, run by `Retrying::deciding`, which sees a
  body left unread as `None`.
- **A repository name in upper case.** Asked 2026-12-13. The OCI
  distribution spec's grammar writes a repository name in lower case,
  and a registry refuses one that is not, so reading one leniently moves
  the refusal from the client to the registry. Taken if a registry
  serves a repository whose name it writes in upper case.
- **A poll that knows an item changed after the mark by its id.** Asked
  2026-12-13. An item keeps its id when it changes, so a cursor that
  knew one after the mark by its id would hold every id ever announced,
  without a bound, and a poll answers what changed. A caller that
  announces an item once for each of its states sorts what changed by
  the record it keeps of what it announced. Taken if a poll's answer
  must be told apart from a change by something a cursor can bound.
- **A secret that carries when it stops being valid.** Asked 2026-12-12;
  the owner chose to keep it out. A `Secret` is a value with no time in
  it in every language: a caller whose tokens expire holds the time
  beside the token, as oauth's `Held` does, and tells its own scrubber
  then. Taken if a second caller needs the time carried through a
  `Request`, and then on http's `Credential`, not on `Secret`.
- **A Postgres answer waited for without end.** Asked 2026-12-12. A
  wait with no bound ends only when the host declares the socket dead,
  which may be hours and is no answer a library should promise; a caller
  that wants the old feel sets P9.52's answer bound as long as it likes.
- **Invoices, OData and uploads.** Domain pieces more than plumbing; each
  is taken when the owner asks for it.
- **A private key armoured under another label.** `pem::armour_private`
  writes `PRIVATE KEY` alone. Only that and `ENCRYPTED PRIVATE KEY` are
  RFC 7468's labels of a private key; `RSA PRIVATE KEY` and
  `EC PRIVATE KEY` are older forms with DER of their own. Taken when a
  caller needs one, its labels a closed set and its PEM a `Secret`.
