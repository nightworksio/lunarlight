# TODO: what the kit and the framework grow

Work packages P9.130 to P9.156, P9.163 to P9.170, P9.173 to P9.186, P9.189 to
P9.199, P9.210 to P9.217, P9.219 to P9.234 and P9.257 to P9.260: what a
self-hosted application, its clients and its plugins need of the kit. [TODO.md](../../TODO.md) holds the order, the
rules and every other package. Each box lands whole, with its vectors, its
twins and its docs, as a pull request of its own or a stack of them.

## Clients written from a contract

- [x] **P9.130 `codegen`: an integer as wide as its `format`.** (agent:
      `lunarlight-extractor`, S) `uint32` is a `u32` in Rust, whose
      `i64` holds no `uint64` past its half.
- [x] **P9.131 `codegen`: a name taken twice is refused.** (agent:
      `lunarlight-extractor`, S) Two names a language writes alike are an
      error that says both, rather than numbered, unless a caller asks
      for numbers.
- [x] **P9.132 `codegen`: open unions.** (agent: `lunarlight-extractor`,
      M) A union told apart by a tag, and a closed set of strings, each
      with a place for a value the client was not generated with.
- [x] **P9.133 `codegen`: PHP as array shapes.** (agent:
      `lunarlight-extractor`, M) A phpstan type for each type of the
      model, for a client whose values are the arrays `json_decode`
      gives.
- [x] **P9.165 `codegen`: a scope of names.** (agent:
      `lunarlight-extractor`, M) `Scope` numbers a name that is taken as
      the generator does, or cases a text and reports its name as a typed
      `Unnamed`: a text that gives no name, two sources of one name, a
      reserved word; a call that is refused takes nothing. A name is
      ASCII; case is folded in PHP's types and functions and where a
      scope is asked to; a scope holds 1024 names of 255 bytes; and it
      does not nest.
- [x] **P9.166 `codegen`: a text that stays plain in a doc comment.**
      (agent: `lunarlight-extractor`, M) `inert` writes a text from
      anywhere so that rustdoc and `doctest` run nothing in it, no tag is
      read in it and it shows no link and no HTML; `span` writes one as
      inline code. A schema's description is written through `inert` in
      every language, unless the generator's `live_markdown` keeps its
      Markdown for a schema the caller vouches for.
- [x] **P9.169 `messageformat`: Laravel's plain messages.** (agent:
      `lunarlight-extractor`, M) A module, Rust only as the placeholders
      are, for a translation tool: the forms Laravel's translator chooses
      between in each locale, by its own table, as a `PluralForms`; a
      plain message read into its segments and their conditions, with the
      segment a count takes; and what the conditions cover of CLDR's
      categories in a locale. Laravel's placeholders are compared by
      their keys.
- [x] **P9.179 `moth-auth`: sign-in by a link.** (agent:
      `lunarlight-extractor`, M) `MagicLinks` mails a person a link that
      signs them in: a `token` of its own purpose, fifteen minutes
      unless the application says, spent once through its `Spend`. Who
      may sign in is a port of the application's, asking answers alike
      whoever the address is of and is held to a limit for each address
      and each client, and the mail is the application's words with the
      link escaped in its HTML part, through the port a password's
      notices take. Every refusal is one `link`, its reason the log's.
      The callback signs nobody in on `GET`, as the specification says.
- [x] **P9.177 `codegen`: a property's name in TypeScript.** (agent:
      `lunarlight-extractor`, S) `property` writes a name bare where it
      is the same name and quoted where it is not: a kept word bare, a
      name of digits or beyond ASCII quoted, and `__proto__` computed.
- [x] **P9.178 `codegen`: files a formatter finds nothing to change in.**
      (agent: `lunarlight-extractor`, M) The generator writes Rust as
      rustfmt does and TypeScript as Prettier does, each with its
      defaults: a line a name makes too wide is broken where the
      formatter breaks it, or marked as one it leaves, and a number is
      spelled as Prettier spells one. The lines both are held to are a
      fixture each formatter writes, which `just codegen-layout` makes
      again and CI compares.
- [x] **P9.175 `mcp`: a Model Context Protocol server.** (agent:
      `lunarlight-extractor`, L) A server of the protocol as a state
      machine in the engines layer: tools, resources and prompts, with
      ping, cancellation, progress and paged lists, in `2025-11-25` and
      the two revisions before it. Its transports are stdio's lines and
      the whole of streamable HTTP, with sessions and resumed streams,
      as values a host route drives. The crate, its vectors, its fuzz
      targets and its TypeScript twin are written. Sampling, elicitation,
      roots, tasks, completion and authorization wait.
- [x] **P9.134 `moth-contract`: the whole of an API.** (agent:
      `lunarlight-extractor`, L) A schema made at run time; several
      answers to an operation, and one written in place; a credential in
      a header; an operation that streams events, or answers a file; a
      parameter given more than once; and typed refusals. With it, a
      client in each language is written from an `OpenAPI` document.

## Files and processes

- [x] **P9.135 `files`: a directory's own work.** (agent:
      `lunarlight-extractor`, L) Moving, asking whether a file is there,
      making a directory, listing names and directories, the time a file
      changed, creating one only where none is and holding it open, and
      unpacking a tar archive beneath a root.
- [x] **P9.197 `testkit`: `FakeFiles` fails by the path, and another writer
      comes between.** (agent: `lunarlight-extractor`, S) The reads or the
      writes of one path fail, once or always, or every write does, until
      `mend`; and `after_read` runs another writer between a read and what
      follows from it. Any clone sees the same.
- [x] **P9.136 A lock across processes.** (agent: `lunarlight-extractor`,
      M) `claim` keeps a claim in a file that says who holds it, takes over
      one whose process is gone, waits for a turn within a bound, and gives
      each holder a fencing number. `claim-std` tells whether a holder
      lives by a lock the system lets go of as its process ends.
- [x] **P9.137 A service installed.** (agent: `lunarlight-extractor`, L)
      `daemon` writes a unit of systemd, an agent or a daemon of launchd
      and a task of Windows' Task Scheduler, installs, asks after and
      removes each, and touches nothing without its owner's mark.
      `daemon-std` runs the managers' programs.

## Moth

- [x] **P9.138 `moth`: a refusal in the application's own envelope.**
      (agent: `lunarlight-extractor`, M)
- [x] **P9.139 `moth`: a caller admitted before a route is looked for,
      and a route of last resort.** (agent: `lunarlight-extractor`, M)
      `App::fallback` is the route of last resort, and
      `App::admitting_first`, off by default, takes an extractor of each
      request before its route is looked for.
- [x] **P9.140 `moth-tokio`: TLS, several listeners, and bounds for a
      peer.** (agent: `lunarlight-extractor`, L) With them, a deadline for
      a request's headers and one for its body.
- [x] **P9.141 `moth-tokio`: a host without a database.** (agent:
      `lunarlight-extractor`, M)
- [x] **P9.142 `moth`: an `Idempotency-Key` replayed.** (agent:
      `lunarlight-extractor`, M)

## Requests that go out

- [x] **P9.143 `egress`: a client that keeps cookies, a deadline over a
      whole request, the refused ranges as a list, and a rule for a host
      of one label.** (agent: `lunarlight-extractor`, M)
- [x] **P9.144 `egress-tokio`: a `CONNECT` proxy.** (agent:
      `lunarlight-extractor`, L) `egress` reads and judges a request for a
      tunnel, and `TunnelProxy` accepts the connections, dials what was
      judged and copies both ways.
- [x] **P9.199 `egress`, `egress-tokio`: a proxy that asks who its clients
      are.** (agent: `lunarlight-extractor`, M) `TunnelProxy` takes the
      logins it lets in, checks a head's `Proxy-Authorization` against them
      in a time that does not depend on it, and answers one with none or
      another with `407` and a `Proxy-Authenticate`, a kind of `Refused` of
      its own. No note holds a login. Asking nobody is `Admits::Anyone`,
      which its application writes.

## Problems, keys and proofs

- [x] **P9.145 `problem`: a state, several remedies, steps, and what a
      code itself means.** (agent: `lunarlight-extractor`, L) `Remedy`,
      `Step` and `State`, each remedy and step a sentence of its own or a
      text, `Code::means`, `marking_detail` for a detail withheld, and
      `Wire`, the form an application chooses, which `moth`'s `App::wire`
      takes. In Rust, TypeScript, PHP, Go and C, with vectors.
- [x] **P9.146 `webauthn`: the FIDO Metadata Service, and roots for each
      model.** (agent: `lunarlight-extractor`, L) `Models` holds an
      attestation to the roots of the model it names and refuses one
      reported revoked or compromised, `MetadataService` fetches and checks
      FIDO's metadata, its certificates against their revocation lists, and
      App Attest takes an attestation without the caller's key id, in Rust
      and TypeScript, with vectors.
- [x] **P9.147 `crypto`: a leaf under a CA with name constraints, a
      PKCS#12 bundle read, and the names of a certificate.** (agent:
      `lunarlight-extractor`, L) A chain is held to the name constraints of
      its authorities, `x509::Authority` issues a certificate within its
      own, and `RustCrypto::unbundled` reads a bundle by its password, in
      Rust, TypeScript and PHP, with vectors.
- [x] **P9.148 Sigstore, keyless.** (agent: `lunarlight-extractor`, L) A
      signature of cosign's and a DSSE bundle checked by Fulcio's identity
      and Rekor's signed entry timestamp. `lunarlight-sigstore` holds a
      bundle to the identity a caller expects, on the word of a trusted
      root handed in: a log's promise and proof, or a timestamp where the
      log is Rekor v2's, and the certificate's transparency. `oci`'s
      `Session::signatures` finds what a registry keeps beside an image.
- [x] **P9.210 A TUF client.** (agent: `lunarlight-extractor`, L)
      `lunarlight-tuf`: the targets of a TUF repository, Sigstore's trusted
      root the first of them, fetched and renewed over `http` and a store
      whose reads are current. A root is followed to the next only as the
      one before it and it itself signed it. A rollback, a freeze and a mix
      of two repositories' files are refused, delegated roles are asked, and
      the public suite of TUF clients runs over it in CI. What it answers is
      what `TrustedRoot::from_json` takes.

## Watching and telling

- [x] **P9.149 Prometheus.** (agent: `lunarlight-extractor`, XL)
      `exposition` reads and writes Prometheus' text format and OpenMetrics
      1.0, and `promql` answers PromQL and Prometheus' HTTP API over any
      store behind its `Samples` port, with one in memory beside it.
- [x] **P9.150 `chat`: ntfy's login and tags, a history read back, and
      Apprise and a plain webhook as targets.** (agent:
      `lunarlight-extractor`, M) `Target::logged_in`, `tags` and
      `Account::of_topic` for ntfy; `Target::apprise`, with its `Tone`, and
      `Target::json_webhook`.
- [x] **P9.151 `redact`: a marker drawn from the value, one of the
      caller's, and a scan for what leaked.** (agent:
      `lunarlight-extractor`, M) `Builder::marker` writes any marker the
      caller names, `Builder::marker_key` draws each from its value under
      a key, and `Redactor::scan` names the rule and the place of each
      secret, in every language `redact` has.

## Small pieces

- [x] **P9.152 `http`: a host and an origin checked apart.** (agent:
      `lunarlight-extractor`, S) `Listening::admits` holds a request's
      `Host` and its `Origin` together, and `admits_host` and
      `admits_origin` each on its own, in TypeScript and PHP too.
- [x] **P9.170 `locale`: the words of address.** (agent:
      `lunarlight-extractor`, M) The words eleven languages address a
      reader with, formally and informally, and where a text has them:
      whole words, each with its bytes and whether it is ambiguous, and
      no verdict. In every twin, with vectors and a fuzz target.
- [x] **P9.198 `locale`: a tag through serde.** (agent:
      `lunarlight-extractor`, S) An off-by-default `serde` feature writes
      and reads a `Tag` as its text, a map's key too, refused as it is
      read, so that a parser names the line.
- [x] **P9.153 `shown` and text for a terminal.** (agent:
      `lunarlight-extractor`, S) A byte that is no text shown as `\xff`, a
      cut at a number of columns and lines wrapped to a width, each with no
      control character, escape sequence or bidirectional override in it,
      over `unicode`'s `columns`. In TypeScript and PHP too, with vectors.
- [x] **P9.154 `yaml` and `config`.** (agent: `lunarlight-extractor`, M)
      `edit::push`, `insert_at` and `remove_at`: a sequence's item added
      and removed in place, refused as `layout` where any other value would
      change, in TypeScript and PHP too. XML and JSON as formats of a path
      in `config`, in TypeScript too. Each with vectors.
- [x] **P9.155 `named`: a budget that adds.** (agent:
      `lunarlight-extractor`, S) `Budget::adding` adds its share of the
      length to its fewest, in every language `named` has.
- [x] **P9.156 `version`, and a command for scripts.** (agent:
      `lunarlight-extractor`, M) Two builds of one release are put in
      order by the `BuildForm` the caller names (`Tag::against_built`,
      `Version::against_built`), and what is not of the form is said to
      have no order. What a script asks of `oci`, `registry`, `version`
      and `forge` is one command, `ask`, which answers JSON to a script in
      any language, so none of them has a Python package.
- [x] **P9.163 `files-forge`.** (agent: `lunarlight-extractor`, L) The
      files port over one branch of a repository on GitHub, GitLab or
      Forgejo: each call one commit the forge takes only where the branch
      holds what was read, a stage of several files with an expectation
      of each, a handle that reads its own writes, and GitLab's guard.
- [x] **P9.164 `secret`, `http` and `egress`: a secret bound to the hosts
      it may be sent to.** (agent: `lunarlight-extractor`, L) Enforced by
      type: the binding is `secret`'s, a request is held to it by `http`,
      and `egress` refuses a redirect off the hosts. The Rust crates,
      their vectors and `oauth` carry it; the twins answer
      `vectors/secret/bound/`, `vectors/http/bound/` and
      `vectors/egress/bound/` before the batch is pushed.
- [x] **P9.167 `json`: a stranger's text read once-keyed and then
      through serde, in one call.** (agent: `lunarlight-extractor`, S)
      `strict::unique` is the bounded reader and then serde, within
      `Limits`, refused as `strict::Unread`, a byte order mark as
      `strict::Mark` says. `llm`, `webhook`, `oci`, `moth` and `translate`
      read through it.
- [x] **P9.189 `store`: the keys under a prefix, a page at a time.**
      (agent: `lunarlight-extractor`, M) `Kv::page` answers a `PageSize` of
      keys and a `Cursor` for the next, beside `list` and `keys`, and
      `kv_conformance` holds every store to it. Each store pages in its own
      order and says which. DynamoDB and Deno KV read a page alone, and
      Spin and Fastly KV read the values of a page's own keys alone.
- [x] **P9.190 `unicode`: Unicode's tables in one crate.** (agent:
      `lunarlight-architect`, M) Letters, small letters, numbers, white
      space and combining marks, what IDNA reads of a character and
      UTS #46's mapping, each at one version, written by one script from
      Unicode's own files. `secret`, `codegen` and `idna` read through
      it, and their twins in TypeScript, Python and Go hold copies the
      script writes.
- [x] **P9.168 `unicode`: where a grapheme cluster ends.** (agent:
      `lunarlight-architect`, M) UAX #29's extended grapheme clusters at
      the crate's one version: their ends in bytes, their count, and
      where the first so many end, which a text held to a limit in
      characters is cut by. Every test Unicode publishes of the rules is
      run, `vectors/unicode/graphemes/` holds the answers for any
      language, and a fuzz target holds the ends of any text.
- [x] **P9.173 `forge`: whose account a token is.** (agent:
      `lunarlight-extractor`, M) `Api::identity` finishes a sign-in that
      handed back a token and no subject: the account's number, login and
      name, and its primary address only where GitHub, GitLab or Forgejo
      marks it verified. The Rust crate, its vectors and the TypeScript
      twin in `forge-admin` carry it.
- [x] **P9.182 `lock`: an async lock with no runtime, and one for each
      key.** (agent: `lunarlight-extractor`, M) A base crate, in Rust
      alone: a lock whose wait is a future over the standard library's
      wakers, first come, first served and safe to cancel, and a lock for
      each key that keeps a key only while it is held or waited for,
      within a bound. `problem` explains the refusal of a key past it.
- [x] **P9.174 `messageformat`: a message written as a pseudo-localised
      one.** (agent: `lunarlight-extractor`, M) `Pseudo` writes a message
      of MF1 or MF2 in the syntax it is read in: its letters accented,
      each text lengthened by a share, and all it says in brackets, with
      every argument, key, markup and tag as its source writes it. A plain
      message of Laravel it writes segment by segment, with each
      condition, `|` and `:name`. The crate, its vectors in
      `vectors/messageformat/pseudo/`, a fuzz target and every twin carry
      it.
- [x] **P9.176 `browser`: screenshots of a page's marked elements.**
      (agent: `lunarlight-extractor`, L) A browser driven over the
      DevTools Protocol or WebDriver BiDi with no I/O; a run that shoots
      each page whole and each element marked with an attribute, cut out
      by the browser, nothing a page answers trusted; and `shots`, the
      tool that starts a local Chrome, Chromium, Edge or Firefox and
      writes each PNG and a manifest. Safari is out: it has no WebSocket
      to drive it over.
- [x] **P9.181 `forge`: what a check came to, written on a commit.**
      (agent: `lunarlight-extractor`, M) A status on GitHub, GitLab and
      Forgejo, one set of states with one a forge cannot say refused;
      and GitHub's check run made and changed, its annotations fifty to a
      request and those sent counted where one fails. The Rust crate,
      its vectors and the TypeScript twin in `forge-ci` carry it.
- [x] **P9.183 `doctor`: a report as the annotations of a check run.**
      (agent: `lunarlight-extractor`, M) A seventh rendering: each check
      that did not simply hold on its line, one about a whole file on
      line 1, and one that points at no file listed apart or put at a
      file the caller names, written as JSON. A `forge` feature, off by
      default, hands each over as the forge crate's annotation. The Rust
      crate, its vectors, the TypeScript twin, the bridge, the C surface
      and the Go module carry it.
- [x] **P9.184 `activitypub`: a key kept from an earlier delivery.**
      (agent: `lunarlight-extractor`, S) `Owned::kept` makes the key an
      inbox checks a delivery with from one the caller keeps and vouches
      for, held to the actor's origin, and `is_kept` tells it from one a
      document confirmed. The Rust crate, its vectors and the TypeScript
      twin carry it.
- [x] **P9.185 `oci`: a listing leaves nothing out unsaid.** (agent:
      `lunarlight-extractor`, S) A catalog passes over a name that is no
      repository and says which. A short page whose `Link` cannot be read,
      and a page with no entry whose `Link` leads on, end no listing. The
      Rust crate and its vectors carry it.
- [x] **P9.180 `files`: the files below a directory, walked.** (agent:
      `lunarlight-extractor`, L) `Files::walk` names every file below a
      directory by pages, in the order of the bytes of the paths, within
      bounds on depth and on files, after a cursor bound to the root and
      the directory it was made for. A branch's walk is pinned to one
      commit, and its handle keeps the last tree it listed.
      `files-std`, `files-s3`, `files-r2`, `files-forge` and `moth-tokio`
      walk, `files_conformance` holds them to it, and
      `vectors/files/walk/` and `aws`'s listing vectors hold the cursor
      and S3's answers.
- [x] **P9.186 `store-forge`: values moved in from an application's own
      files.** (agent: `lunarlight-extractor`, M) `BranchKv::moving` makes
      each value in the commit that removes its old files, is finished
      when it is run again, and is read right after on GitHub. `store`
      tells what it did not write as `foreign`, and `listing` passes over
      it and names it. `message_for` words a key's commit, a part may be
      longer than a file's name, and `parts` lists one level.
- [x] **P9.191 `forge`: what an application that watches and writes many
      repositories asks.** (agent: `lunarlight-extractor`, L) A request of
      an endpoint no flow is for; a batch that keeps the members beside one
      refused; an enterprise's installation; what a delivery and a package
      say of their repository, and four more kinds of event; a package's
      versions read back to the last poll; files and a whole tree written
      from a known head; the container registry's host; whose a GitLab
      token is; and the member an answer did not read for.
- [x] **P9.192 `registry`: a listing read as its registry orders it.**
      (agent: `lunarlight-extractor`, M) A reading back stops by the time
      its listing is ordered by, and Docker Hub's tags are listed by name
      where the caller says. A next page outside the API ends a listing
      and keeps what was read, and a mirror's pages are asked for by
      number. The caller says where and how a Packagist vendor is listed.
      A refused listing says which name it was refused for, and a Docker
      Hub namespace how many repositories it holds. An index's page is
      read where it is answered as plain JSON. The Rust crate, its vectors
      and the fuzz target carry it.
- [x] **P9.193 `markdown`, `chat`: a long text is cut in time in proportion
      to its length.** (agent: `lunarlight-extractor`, S) A line of many
      links, a list of many empty items and a post of many mentions are
      each walked once, and how many mentions a message holds is searched
      for. A base's host past ASCII says how to write it, in every
      language `http` has.
- [x] **P9.194 `chat`: what an application posts to Slack and reads
      back.** (agent: `lunarlight-extractor`, M) A post whose answer is
      long is one that landed. A bot's app told and kept, and the scopes
      of a token of no bot. A button of any value, confirmed in a dialog.
      A line and an answer already written. Each action of a press, a
      Socket Mode envelope read, and a webhook cut for before it has its
      URL. The Rust crate, its vectors and the fuzz target carry it.
- [x] **P9.195 `oauth`, `moth-auth`: where a forge is asked for a sign-in,
      and a provider's keys kept.** (agent: `lunarlight-extractor`, M)
      `vendors::forge` names the endpoints of GitHub, GitLab and Forgejo and
      the issuer of the two that are OpenID providers, on their public hosts
      and on an instance of one's own. `ProviderKeys` fetches the keys the
      `jwks_uri` of a checked issuer's metadata names and keeps them, one
      request at a time and a least time between two whoever asks.
      `Provider::finish_kept` signs in with them. The Rust crates, the
      vectors, the TypeScript twin and the fuzz target carry it.
- [x] **P9.196 `ci`: what the results service's answers do not say.**
      (agent: `lunarlight-extractor`, S) An answer with no readable `ok` is
      a refusal of its own kind, never an empty cache, and a listing with
      no `artifacts` is refused. An entry kept is `Done`, its id known or
      not. An error names the field at fault, and what is wrong with an
      address, and so does the one of the run's ID token. A signed address
      takes its caller's name, or `https` alone. The Rust crate, its
      vectors and the fuzz target carry it, and the TypeScript twin what is
      the ID token's.
- [x] **P9.211 `egress`: a connection is held to the hosts of its secrets.**
      (agent: `lunarlight-extractor`, M) `opening`, `dialing` and
      `outward::checked` refuse, as `misdirected`, whatever would take a
      bound secret elsewhere, before a name is looked up. A dial says which
      secrets it writes, and a trace's collector keeps the hosts of its own.
      The hosts cross the bridge, the C ABI, Go, Python and the extension
      beside each secret's value. The Rust crates, the vectors, the
      TypeScript twins, and the Swift and the JVM packages carry it.
- [x] **P9.212 `mcp-tokio`: a program that is a server of the Model Context
      Protocol.** (agent: `lunarlight-extractor`, M) A `Server` served on a
      program's standard input and output, or on any reader and writer:
      several questions at once, a cancellation that drops the work it names,
      progress and changed lists from inside it, and answers written whole
      within a bound. Its end is the input's, a signal's or a closed
      output's, with a grace. What else the program prints goes to standard
      error. `stop-tokio` holds the signals, which `moth-tokio` stops by too.
- [x] **P9.213 Tools with typed arguments, outside the framework.**
      (agent: `lunarlight-extractor`, L) `typed` is a type with its schema,
      which `moth-contract` hands on, and `mcp`'s `typed` feature has
      `About`, `Input`, `Gives`, `Structured` and `ToolError`, which
      `moth-mcp` hands on. `mcp-tokio`'s `Tools` takes a function by its
      types, and a struct derived for a program without Moth says the crate
      of its `Typed` by `#[schema(crate = "…")]`.
- [x] **P9.214 `secret`: a URL is shown without its query in every
      language.** (agent: `lunarlight-extractor`, S)
      `SecretText::without_credentials` is a URL as a log shows it, held by
      `vectors/secret/address/`. A request, a WebSocket's handshake and a
      connection a policy let be made show theirs by it, and a dry run
      asks for the query by name. The Rust crates, the TypeScript twins,
      the extension, and the Go, Python, Swift and JVM packages carry it.
- [x] **P9.215 A type that holds a URL shows it no other way.** (agent:
      `lunarlight-extractor`, M) What else holds a URL as a `SecretText`,
      such as a reader's options, a link or a list, shows it by
      `SecretText::without_credentials`, and `lunarlight-url`'s `Url`
      withholds its query. `lunarlight-arch` fails a type that derives
      `Debug` over a field that is a URL.
- [x] **P9.216 `http`: a header shows no credential given as plain text.**
      (agent: `lunarlight-extractor`, M) `http::withheld` names the headers
      that carry a credential, and a request, an answer and `Headers` show
      them by it. `Location`, `Link` and `Refresh` show a URL as one, held
      by `vectors/http/credential/header/`. A path held alone loses the
      keys in it, held by `vectors/secret/path/`. An `HttpRequest` of
      TypeScript and a `Target` of the extension hold their parts from
      whatever walks them. The Swift package and the JVM's carry it.
- [x] **P9.217 `messageformat`: Laravel's placeholders by the keys an
      application passes.** (agent: `lunarlight-extractor`, S)
      `laravel_with` finds each key where Laravel replaces it, its span
      ending with the key, and `compare_laravel_with` names each
      placeholder by the longest key it begins with, so `:nm` and `:nmin`
      agree where `n` is passed. `compare_laravel` is it with no keys.
      Rust only, as the placeholders are.
- [x] **P9.219 What an application in a browser does by itself besides.**
      (agent: `lunarlight-extractor`, M) What an application that runs
      `spa`, `client`, `shortcuts`, `dom`, `parts` and `bundle` kept code of
      its own for:
  - `egress-fetch`: a page is answered by its own machine while the browser
    is offline (`http`'s `local::stays_here`, in TypeScript and PHP too).
  - `parts`: rows that hold links leave them links, a step past an end says
    so, a step from a row that is filtered out goes to the nearest there is,
    and Shift chooses the rows it walks over.
  - `shortcuts`: a `<select>` keeps the keys it is gone through by, and a
    shortcut may be declined at a moment, by `leptos` too.
  - `dom`: late content takes the focus only from where it was.
  - `bundle`: script and module below a directory, a start that is no inline
    script, and a page that is a binary.

  Rust and TypeScript answer alike, by the vectors, and `page.sh` tries what
  is a page's in Chrome.
- [x] **P9.220 `mcp-tokio`: a grace for each end, and every revision on
      standard input and output.** (agent: `lunarlight-extractor`, M)
      `Serve::end_grace` is what is under way given once the input ended, and
      `Serve::stop_grace` once the program is told to stop.
      `Session::on_lines`, in Rust and in TypeScript, answers a client of
      `2026-07-28` that sends no `initialize`, beside a session of an older
      revision or without one, held by `vectors/mcp/session/lines/`.
- [x] **P9.221 A `304` answers only whoever asked what changed.** (agent:
      `lunarlight-extractor`, M) A server may answer `304` to a request that
      carried no validator. `http`'s `Validators::unchanged` is the one place
      that reads it, and `forge`, `feed`, `registry` and `webauthn` go through
      it. Only what `conditional` makes of a flow of `forge`'s bytes, or of
      `registry`, finds that nothing changed; elsewhere such a `304` is
      refused. Vectors in `http`, `forge`, `feed` and `registry`.
- [x] **P9.222 `forge`: what a tag points at, and a listed tag completed.**
      (agent: `lunarlight-extractor`, M) A tag of a blob or a tree is found
      with it as its `TagTarget`, so a poll that reads each new tag passes
      over it, and an id whose kind the forge does not say is no commit.
      `Repository::complete_tag` asks for what a listed tag lacks and no more:
      one request on Forgejo, none on GitLab, whose annotated tag names a
      commit that `confirm_tag` settles for whoever builds from it. Rust and TypeScript, with vectors
      in `forge`.
- [x] **P9.223 A part of a listing is not called the whole.** (agent:
      `lunarlight-extractor`, M) A listing of `forge` tells a full page by the
      size its own URL asks for, so none asks for one size and compares with
      another. `whole` is false where the forge, or a registry, counts more
      than was listed, and of as many files as GitHub lists of a pull request.
      Rust and TypeScript, with vectors in `forge` and `registry`.
- [x] **P9.224 `secret`: what showing a URL costs.** (agent:
      `lunarlight-extractor`, S) A URL of 8 KB made of words is shown in a
      tenth of the time or less, with each answer the same: a segment too
      short to be a key, or of one kind of characters, is let go before a
      list is read. In Rust, TypeScript, Go and Python.
- [x] **P9.225 `messageformat`: a plain text pseudo-localised around what it
      has to keep.** (agent: `lunarlight-extractor`, S) `Pseudo` writes a
      message in the syntaxes it reads. A caller with another, such as
      i18next's `{{name}}`, Android's `%1$s` or vue-i18n's `@:key`, finds the
      placeholders itself and hands the text with the ranges of its bytes to
      keep: those stay as they are, count for no length and are read by no
      parser. A range out of order, past the end or within a character is
      refused by a kind of its own. In every language that has `Pseudo`, with
      vectors.
- [x] **P9.226 `textmark`: a name around a text that nothing shows.** (agent:
      `lunarlight-extractor`, M) An application marks each of its translated
      texts with its key, and the key is read back from the page the text came
      to be on. The markers take no room and change no line and no direction,
      are left by HTML, and say so where a page cut or changed them. A text is
      marked whole or in the parts a message is filled in around, which
      `messageformat` tells of a message. Rust and TypeScript, with vectors.
- [x] **P9.227 `browser` and `shots`: the picture of each marked text.** (agent:
      `lunarlight-extractor`, L) A page is looked through for its marked texts,
      in its open shadow roots, its frames of the same origin and the
      attributes a person meets, and each that is seen is shot with a box
      around it. What was not looked into is counted. Steps before the pages
      sign in, each value a secret that `shots` reads from the environment by
      its name. Both protocols, Rust and TypeScript, with vectors, and tried in
      Chrome and Firefox in CI.
- [x] **P9.228 `store-forge`: a file planted in the branch stops nothing.**
      (agent: `lunarlight-extractor`, S) A file longer than an answer is read
      within, at a key's path, is `foreign`, so a listing names it and answers
      the rest, and a value that could not be read back is refused before it
      is written. `moving` and `import` read the tree below what their keys
      share. A token that may not write is refused after a few requests, as
      `forge` makes a blob before it compares the files, in Rust and
      TypeScript, with vectors. `NoBranch` tells a branch that is not there.
- [x] **P9.229 `store-forge`: a forge's error as a store's.** (agent:
      `lunarlight-extractor`, S) `store_error` says which of a forge's
      refusals may pass and keeps the forge's error as the source, so an
      application that writes its own store on `forge` tells them alike.
- [x] **P9.230 `forge`: many files read at one commit.** (agent:
      `lunarlight-extractor`, M) `read_files` finds each file with the
      revision a write names, in one GraphQL query on GitHub, and tells what
      is no file or too long of its own path. Rust and TypeScript, with
      vectors.
- [x] **P9.231 `forge`: an owner's repositories by REST.** (agent:
      `lunarlight-extractor`, S) `repositories_by_rest` lists them through
      pages that answer 304, in an order and with subgroups, as
      `repositories` does. Rust and TypeScript, with vectors.
- [x] **P9.232 `forge`: a branch with no history of any number of files.**
      (agent: `lunarlight-extractor`, S) `found_branch` makes one on GitHub
      of `Files`, the branch last. Rust and TypeScript, with vectors.
- [x] **P9.233 `forge`: who did what, in the webhooks read.** (agent:
      `lunarlight-extractor`, S) A workflow run says when it changed and who
      started it, GitLab's author is named where they acted, and a draft made
      ready is an action of its own. Rust and TypeScript, with vectors.
- [x] **P9.234 `forge`: the webhooks of plans, deployments, alerts, checks,
      reviews and comments.** (agent: `lunarlight-extractor`, L) Eight kinds
      of event: `milestone`, `deployment`, `alert`, `check`, `check_suite`,
      `review`, `comment` and `merge_group`, as GitHub, GitLab, Forgejo and
      Gitea send them. Rust and TypeScript, with vectors of the payloads each
      vendor documents.
- [x] **P9.250 `chat`: more of what a Matrix bot reads and answers.** (agent:
      `lunarlight-extractor`, M) A press is read from a reply the caller
      kept, a sync asks for as many of a room's messages as the caller sets,
      and an answer is of as many messages, each within a most of its own.
      Slack's response URL takes five whatever is set. Rust, with vectors.
- [x] **P9.251 `chat`: a Discord role, and who may view a channel.** (agent:
      `lunarlight-extractor`, M) A role says what it grants, where it stands,
      and who may mention and give it; a bot's standing says which roles it
      may give. A channel's viewers follow from its overwrites, its server's
      roles and its server's onboarding, and an answer that does not say all
      of it is refused. Rust, with vectors.
- [x] **P9.252 `chat`: what a Matrix room's state says.** (agent:
      `lunarlight-extractor`, M) Its power levels, with the power its
      creators have from room version 12 on, its join rules and its history's
      visibility, each as the specification has it where it was never set.
      Rust, with vectors.
- [x] **P9.253 `chat`: what a Mastodon server allows.** (agent:
      `lunarlight-extractor`, S) The most characters of a status, what a web
      address counts as, and whether the account approves its followers.
      Rust, with vectors.
- [x] **P9.254 `glob`: `?` read as itself, and what could still match.**
      (agent: `lunarlight-extractor`, S) A format whose one wildcard is `*`
      reads `?` as a character, and a walk passes over a directory that leads
      to no path a glob matches. Rust, TypeScript and the PHP extension, with
      vectors.
- [x] **P9.255 `chat`: until when a Discord bot is timed out.** (agent:
      `lunarlight-extractor`, S) A bot's permissions and its standing say
      that a timeout holds it back, and until when, so that a permission
      missing for the while is told from one never granted. Nothing is said
      of the server's owner or an administrator, whom none holds back. Rust,
      with vectors.
- [x] **P9.256 `chat`: a message gone with what it was in is deleted.**
      (agent: `lunarlight-extractor`, S) A deletion is done where a Discord
      channel or a Teams conversation is not there, and where Matrix leaves
      a `404` to say so. A Discord webhook that is gone leaves what it
      posted, and a Discord or Matrix `404` with no code of the vendor's is
      not its word, so each is a refusal. Rust, with vectors.
- [x] **P9.257 `forge`: GitLab's pipelines of a scope.** (agent:
      `lunarlight-extractor`, S) `RunQuery::scope`, `unsupported` on GitHub
      and Forgejo. Rust and TypeScript, with vectors.
- [x] **P9.258 `forge`: the tags the newest first.** (agent:
      `lunarlight-extractor`, S) `tags_newest_first` lists them so on every
      forge, and a poll of it stops at a name it knows on GitHub too. Rust and
      TypeScript, with vectors.
- [x] **P9.259 `forge`: a file read again keeps its path, and a refusal is
      told.** (agent: `lunarlight-extractor`, S) `ReadFile` started again after
      a blob names its file, and `commit_files_graphed` is `declined` where
      GitHub shows the token none of the repository or of a file. Every link in
      the crate's documentation resolves. Rust and TypeScript, with vectors.
- [x] **P9.260 `oauth`: a forge's other endpoints.** (agent:
      `lunarlight-extractor`, S) `Instance` names where a device asks for its
      codes, where a token is revoked and where it says what it is, and
      `TokenInfo` asks and reads GitLab's. Rust and TypeScript, with vectors.
