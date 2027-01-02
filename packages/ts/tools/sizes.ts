// What each entry of a package adds to a bundle, minified and gzipped, against what it may add.
import { gzipSync } from 'node:zlib';
import { join } from 'node:path';

import { build } from 'esbuild';

import { components, entriesOf } from './files.ts';

/**
 * In bytes, by entry: `component` for a package's `.`, and `component/x` for its `./x`. A budget is
 * raised on purpose, in the change that needs it.
 */
const BUDGETS: Readonly<Record<string, number>> = {
    // A request's date and signature header, since it reads every document and delivery as the
    // Rust crate does; its keys are read by `crypto`, and sign and check through
    // `crypto-rustcrypto`.
    // Raised for what `lunarlight-signature` says of each refusal of a signature and of a digest.
    // Raised for a request's date written as http writes one, from the crate's names.
    // Raised near 2,700 for RFC 9421's signatures, which an inbox reads first and a delivery is
    // made with, and what each refusal of one says.
    activitypub: 15_100,
    // The breaker with its hash of a target, the JSON it is kept as and what refuses one that is
    // none, which quotes a kept text by its first characters; UTF-8 and the cut are `shared`'.
    // Raised for the token bucket and its rate, worked out in whole numbers past 2^53 as Rust's
    // 64 bits are, and the JSON it is kept as.
    backoff: 2_700,
    // Both protocols' frames, the run over them and the measuring function it hands a browser,
    // with the JSON reader of a frame, the reader of an address and base64 read strictly; a key as a
    // keyboard sends it, and the elements of a page as a screen reader is handed them. Raised for
    // the marked texts, whose names `textmark` reads, the functions that find one and draw a box
    // around it, and the steps before the pages, whose values are `secret`'s. Raised for the id and
    // the arguments of what each reason says.
    browser: 12_800,
    // A binary structure's bytes read big-endian, and lower hexadecimal told.
    bytes: 700,
    // A date as the days from 1970 and back, by Howard Hinnant's algorithms, whether a year is a
    // leap year, and the days of a month. Raised for the grammar of RFC 3339's dates, times and
    // moments.
    // Raised for a year and a count held to what the calendar reaches.
    calendar: 1_000,
    // The reader of CTAP2's canonical CBOR, each item asked as the crate asks it, with an integer
    // held whole as a bigint; UTF-8 and the order of bytes are `shared`'. Raised for
    // the id and the arguments of what each refusal says.
    cbor: 2_600,
    // Raised for the reader of a path template, which refuses one as `lunarlight-http` does and in
    // its words. Raised for the id and the arguments of what each refusal says. Raised for why no
    // connection was made, and for each place of a credential and each stray as a message.
    // Raised for the rest of a path, which a template may end in.
    cassette: 11_800,
    // Each CI told by its variable, the request for the run's ID token and its answer read, and the
    // JWT's claims checked; base64url is `crypto`'s, the request, the URL's checks and the request
    // token's `http`'s. Raised for a JSON value on one line of a log, its `#`, control and
    // invisible characters escaped, the last by `shown`'s list, and for what is wrong with the URL
    // to ask, named by a refusal of it. Raised for the id and the arguments of what each refusal says and
    // is explained by.
    // Raised near 1,500 for what a job writes to its log, its outputs and its summary, written as
    // the crate writes it, and for a place an annotation leaves out. Raised for the few characters
    // that are held of an open line.
    ci: 5_800,
    // The host's clock, and one that is stopped, which refuses what no clock tells; and the whole
    // second an instant is in.
    clock: 500,
    // An event, its data and its message, the JSON format and its batch, and the HTTP binding with
    // the words of each refusal, near 700 of it; JSON is `json`'s, a media type, a URI and a span's
    // context `http`'s and a moment `calendar`'s.
    cloudevents: 4_800,
    // A `.env` and an INI reader and editor, Qt's escapes and typed values with them, regions, the
    // marker, dotted paths, the check that a value set reads back, an error's column and key path,
    // and a refusal of the TOML made this package's. YAML is `yaml`'s, TOML `toml`'s and SHA-256
    // `shared`'. Near 6,700 of it is a PHP file that returns an array, edited in place: its own
    // reader of PHP's strings, heredocs, comments, brackets and integer keys in every base, the
    // edits of json's session with each string's quotes and escapes kept, and the layout a person
    // writes, aligned `=>` and trailing commas among it. Raised for a value at a path of JSON, whose
    // reader and edits are `json`'s, and of XML, read by `bytes` and written in place here.
    config: 18_200,
    // The four languages' reserved words, the literal of each and the writer; the characters that
    // show as nothing are `shown`'s, and a name's words and casings `named`'s. Raised for the
    // generator of a client's types from a schema's model: the plan that names every type, and the
    // writer of each language, near 4,500 of it; the model is `schema`'s. Raised for open types,
    // which types can hold a value the schema does not say yet and the type of one in each
    // language, near 2,300 of it; and for phpstan's types of the arrays json_decode gives in PHP,
    // near 900; for options named by their one member, near 100; and for a type's name kept as it
    // is, near 50. Raised near 1,000 for a scope of names: the names taken and the number that
    // frees one, a text cased and reported, each refusal with what it says, and the character
    // beyond ASCII a name would lose; the tables it reads those by are `unicode`'s. Raised
    // near 2,200 for the files of Rust and TypeScript as rustfmt and Prettier write them: where
    // each breaks a line that is over its width, how each sorts what a file names, and a number as
    // Prettier spells one.
    // Raised near 4,600 for a type that holds a secret, which no printed form of
    // it shows in any language, a field's default, Python's shapes, and what a caller writes files of
    // its own with. Raised near 4,700 for the dict and the list Python's shapes are held in, which
    // print without their secrets: their text as it is written beside the types.
    // Raised near 1,200 for the words Go, Java and Swift keep, their escapes and comments.
    codegen: 30_700,
    // A robots.txt read line by line, its groups gathered for a crawler, a path and a rule
    // percent-encoded alike and matched with one place to go back to, its steps counted; a sitemap
    // read through the XML reader and written with its escapes. UTF-8, the XML reader and a
    // refusal on its line are `shared`', and an escape read and written `encoding`'s.
    // Raised for whether an address is within its sitemap's own site.
    crawl: 4_600,
    // The DER and PEM of every key, the DER reader with its tags of any number, the JWK reader
    // with its strict JSON, a COSE key with the CBOR reader beneath it, the algorithm table, the
    // keys of an agreement and of a push subscription, the JWK set and JWS compact reader, a JWT's
    // header and claims written in the order given, each claim checked as it is added, VAPID's
    // key, contact and claims, with what each refusal says, the digest of framed parts with the
    // buckets read from one, and X.509 certificates read, leniently or strictly, and their chains
    // checked, near 3,600 of it, and a certificate made by its own key; a JWK set
    // written as an issuer publishes it, and the ciphers a value is sealed with by name; a
    // password's hash read, written, made and checked in its three forms, with Argon2id, the
    // BLAKE2b beneath it and bcrypt's Blowfish, whose tables are worked out from π, near 5,000 of
    // it; SHA-256 is `shared`'. Raised for a certificate's names read by their kinds, a chain held
    // to its authorities' name constraints, and a certificate an authority issues, near 2,400 of it.
    // Raised near 800 for a revocation list read and a chain held to its issuers' lists.
    // Raised for an authority of the caller's own, made with the names it permits and its path,
    // and for a sealing key.
    // Raised for the id of what each refusal says.
    crypto: 28_400,
    // Every signature of the ports made and checked with WebCrypto, Ed25519 checked strictly
    // before WebCrypto is asked, and ML-DSA checked without it, with SHAKE of its own, near 2,300
    // of it; ECDH on P-256, and the records of the aes128gcm coding and of a push message; and a
    // value sealed with AES-256-GCM or with ChaCha20-Poly1305 of its own, which WebCrypto does not
    // carry, near 1,100 of it; a certificate and its key written in a PKCS#12 bundle, near 1,400
    // of it; a word's turns and halves are `shared`'. A crypto error it throws says why in words of
    // `crypto`'s, the kind of a key it gives no public half of among them, and an Ed25519 key's
    // seed is read out of its PKCS#8 by `crypto`'s reader. Raised for an HMAC under a shared key,
    // an RSA key drawn, and a bundle written at no fewer iterations than the floor; and
    // for a bundle read within its bounds, triple DES and RC2 with it, which WebCrypto does not
    // carry, near 4,300 of it. Raised for a value sealed under a sealing key, and for one read in
    // the earlier form.
    'crypto-rustcrypto': 14_300,
    // A file's rows cut and its delimiter found within its limits, the cells of a row among them,
    // and a row written with each cell guarded and quoted; its bytes are read as UTF-8, UTF-16 or
    // Windows-1252 by `lines`' decoders, and a text's UTF-8 is `shared`'.
    // Raised for the id and the arguments of what each refusal says.
    csv: 2_900,
    // A report's findings with their evidence and places, and its renderings: text, JSON,
    // GitHub's annotations, a step's summary kept within its size, SARIF and GitLab's Code Quality
    // with the fingerprint the two share; a workflow command's escapes are `ci`'s, the digest
    // `crypto`'s and a value's secrets `secret`'s. Raised for an application's own object, read
    // with each key once and written compacted as it was spelt, near 150 of it; and for a
    // seventh rendering, a report as the annotations of a check run, each check placed or listed
    // apart, as records and as JSON.
    // Raised for what a report says around its findings, each a message told in a language.
    doctor: 5_000,
    // Base64 in its four spellings, each read back as it is written, and the one lenient reader;
    // hexadecimal in either case; and the percent-encoder and decoder over bytes with the two sets
    // an encoder keeps.
    encoding: 1_500,
    // Each forge's requests and answers read as the Rust crate reads them, the files on a branch,
    // their base64 and the several requests of GitHub's commit of several files, a commit's
    // checks, a branch's required checks and a kept comment, a webhook delivery named by its
    // headers and its push, release, pull request or run read, and a GitHub App's JWT, its
    // installation looked up and its token asked for, held to what was asked and revoked, and a
    // listing of issues, pull requests, commits or releases read back by a poll, each item weighed,
    // issues asked for since the mark, with no validators on Forgejo, and commits cut where a parent
    // was not reached, or every item listed handed back judged fresh or not, and GitLab's issues
    // asked without the confidential; its links, its flows, its timestamps and the poll's reading
    // are `http`'s, base64 `encoding`'s, a JWS `crypto`'s, and a moment's date `calendar`'s.
    // Raised for a repository's tags followed to their commits, its milestones, deployments and
    // their statuses, CI variables, merge queue and security alerts, GitHub's GraphQL mutations
    // and GitLab's query of vulnerabilities written out whole, an owner's packages and activity,
    // and a webhook's issue event, each read as the Rust crate reads it. Raised for a branch to be
    // made held to the names git gives a branch. Raised for a check's fields taken as one, a
    // branch rule read by itself and a tree's path read as its forge writes it. Raised for a branch
    // removed and moved, and a refusal that says whether it may pass later and the file it names.
    // Raised for a pull request edited and closed, and one way of keeping a comment or a pull
    // request, which stops at the page it finds it on. Raised for the last commit that changed a
    // path, and for a change committed from the head a caller names. Raised for the host of the
    // container registry beside an API. Raised for an enterprise an app is installed on, and
    // for the repository a package is linked to as the forge describes it. Raised for packages said
    // to be the newest first, for a request of a path held below the API, and for the member an
    // answer did not read for. Raised for GitHub's branch moved from its head alone, near 750 of it.
    // Raised near 1,500 for a listing read until the caller's rule stops it.
    // Raised for the id and the arguments of what each error says. Raised for a login held to the
    // characters its forge names accounts by, and for what is caught held to its class.
    forge: 38_300,
    // The building blocks of the families' packages, each an entry a family imports alone for what
    // it needs. Built alone, each holds what it re-exports of the core, which the families share
    // with `forge` in a bundle, and the error the core refuses with, near 2,100 of it, is in each.
    // Raised, with each family's, for the member an answer did not read for.
    // The security alerts below any URL of GitHub's or any group of GitLab's: how GitHub lists them
    // and what GitLab's GraphQL API is asked of a group, with the readers of an alert and of a page
    // of a GraphQL connection. Raised for a vulnerability as GitLab's webhook describes one.
    // Raised for the id and the arguments of what each error says.
    'forge/family/alerts': 8_700,
    // What an answer is held to, and what a refusal keeps of what the forge said.
    // Raised for the id and the arguments of what each error says.
    'forge/family/answer': 4_600,
    // The requests below a repository or an owner, a body written as the Rust crate writes it, and
    // a number or a name put into a path or a query, with where the CI variables are, which brings
    // the reader of a variable. Raised near 10 for the Base64 a file's content is read by, which
    // is `encoding`'s, and for a kept item's marker.
    // Raised for the id and the arguments of what each error says.
    'forge/family/ask': 5_300,
    // A file's path taken as the core takes it, what asks for a file's bytes alone, and a commit of
    // files written as the core writes one: a change checked, its one request where a forge takes
    // it whole, a blob made, and what a forge answers it made, and a branch to be made held to the
    // names git gives a branch. Raised for the ladder of GitHub's Git data API, near 1,200 of it:
    // the request of each rung, the blobs, the tree, the commit and the reference, the sha read
    // from each answer, and the refusal a branch that moved on is told by, which a branch with no
    // history climbs from nothing. Raised for the move of a branch from one commit alone, with the
    // GraphQL request and the readers of its answer, near 1,900 of it, which `forge` holds too.
    // Raised for the id and the arguments of what each error says.
    'forge/family/files': 7_600,
    // A GraphQL request and its readers, a connection's pages, a node written as its JSON and a
    // tag's message. Raised for a mutation's request of what a file holds, its body sealed.
    // Raised for the id and the arguments of what each error says.
    'forge/family/graphql': 5_700,
    // How a listing asks for a page, and an item weighed as a poll weighs it.
    // Raised for the id and the arguments of what each error says.
    'forge/family/listing': 3_800,
    // The readers of an answer's JSON, an app's permissions, a day, who may see a repository, and
    // each member of a pull request as GitHub and Forgejo write one, read with its accounts. Raised
    // for a repository described beside a delivery or a package.
    // Raised for the id and the arguments of what each error says.
    'forge/family/read': 6_050,
    // Each family of the forge's calls, a package of its own: its calls, each a free function of the
    // core's repository, owner or API, and what each finds; the flows, the readers and the core's
    // items are `forge`'s.
    // Raised for whose account a token is: the account read as each forge writes it, the list of
    // its addresses, and the caps a login, a name and an address taken are held to. Raised for
    // whose a GitLab token is, whether it is active and its granular scopes. Raised for the login
    // of a token's account without its addresses.
    // Raised near 1,200 for a token's scopes, an account by its login or its number, an app
    // installation's login, a group by its path, and a hook's masked parts.
    'forge-admin': 8_400,
    // Raised for a commit's checks asked again by the validators of each page of their listings,
    // and for a run, its failed jobs or one job started again. Raised for what a check came to
    // written on a commit: a status as each forge names its state, GitHub's check run made and
    // changed, each text held to what GitHub documents, and its annotations sent fifty to a
    // request with those sent counted where one is refused.
    // Raised for the id and the arguments of what each error says.
    'forge-ci': 6_200,
    // Raised for a branch made with no history, its first commit through GitHub's Git data API or
    // in an empty repository through GitLab's and Forgejo's, and one ensured, made only where a
    // read finds none; and for a set of files written, each read and asked of, and those that
    // change committed a hundred a commit, with its error of the commits made before a refusal.
    // Raised for a tree whose absence is confirmed by the directories above it.
    // Raised for the id and the arguments of what each error says.
    'forge-contents': 5_600,
    // A webhook delivery named by its headers and its push, release, pull request, run or issue read
    // from its body; the items it holds and their readers are `forge`'s. Raised for the repository
    // each names as the delivery describes it, and for a reference made, a package published, a
    // repository changed and an installation's repositories. Raised near 2,500 for a milestone, a
    // deployment, an alert, a check, a check suite, a review, a comment and a merge queue's group.
    // Raised for who acted on a pull request and whom it asks, a deployment's tier, and when
    // a run stopped.
    'forge-events': 8_100,
    // A caller's own GraphQL queries, mutations and connections, and the batch of several
    // repositories' releases and tags in one query; the GraphQL request and its readers are
    // `forge`'s. Raised for many files read in one query, each blob's size read as Rust's `u64`
    // reads one, and for a change written on a GitHub branch in one query and one mutation.
    // Raised for a batch's member that GitHub refuses alone, and for files and a whole tree
    // written from a head the caller knows. Raised for many files read at one commit, each with
    // its revision, and for a branch made of files with no history. Raised near 350 for a
    // repository's tags the newest first, and a read GitHub refuses in part. Raised near 450 for
    // a branch founded of files of any number on every forge.
    'forge-graphql': 8_300,
    // Raised for the pull requests from one head, each read in detail to pass over a fork's, and
    // the pull request of a branch kept up to date.
    'forge-pulls': 6_500,
    // Discord's and Slack's sessions, the WebSocket addresses and Retry-After. Raised for the id and
    // the arguments of what each error says.
    gateway: 7_700,
    // The reader of a glob into its steps, the matcher that walks a path once, the sweep that
    // compares two globs pair by pair, a class's characters as ranges, and the walk that keeps
    // each place's trail of what its wildcards took; UTF-8's lengths are `shared`'. Raised for the
    // path written back from what the wildcards took, each text held to what its wildcard takes,
    // and for a word, which the walk keeps two places for, and white space is `shared`'.
    glob: 5_700,
    // The module a package was given, and why it has none; raised for a module that is required,
    // and the refusal of the package's own code in its place.
    // Raised for a credential beside an answer, read in one place.
    // Raised for a module that broke off, which every package that holds it asks nothing more.
    handoff: 1_250,
    // A playlist read line by line within its limits, the known tags with their forms and the
    // attributes that are addresses, an attribute list split by its grammar, the types a value is
    // read as, variables defined and their references replaced within a budget, and a rewrite of
    // the addresses checked to read back; UTF-8 and the refusal on its line are `shared`', a
    // reference resolved and a query decoded `http`'s, the lines `lines`' and the address held
    // as a secret `secret`'s.
    // Raised near 1,300 for every address of a text that
    // need not be a playlist, found and rewritten.
    hls: 7_600,
    // What a label may hold, read from `unicode`'s tables: the rules of a U-label, the joiners, the
    // Bidi rule and Normalization Form C, near 2,600 of it; Punycode is `shared`'. Raised for UTS
    // #46's mapping, with `toAscii`, its options and the id of each refusal.
    idna: 3_800,
    // Addresses and ranges read step for step as the Rust crate reads them, IANA's special-purpose
    // registries, whole, which are near 900 of it, and whether an address is public. Raised for
    // the ranges whose addresses are not, as a list in order.
    ip: 4_000,
    // An HTTP date, a Retry-After, a rate limit's fields, an RFC 3339 timestamp with its
    // annotations read a run at a time, the whole of a structured dictionary's reader, a host name,
    // a base with the origin every reader of a URL finds and a URL's host and port read one way, a
    // reference resolved and the links of RFC 8288, each read byte by byte as the Rust crate reads
    // it, strictly, with a link that cannot be read passed over or as written, and the next page of
    // a listing resolved and held to its origin, through links read strictly or as written,
    // a percent-encoded text read strictly and a form's fields read, which four packages above it
    // share, a media type read with its essence and its suffix, cookies read and written, the
    // moments and seconds a written one takes checked, and kept in a jar by origin or by host,
    // which checks each as RFC 6265bis does (near 1,500 of it), an idempotency key made, carried
    // and read, how a request went unanswered with a URL held as a secret text shown without its
    // secrets, a JSON call, the `Authorization` a request carries and a credential checked for a
    // header with the sentence and the problem a refused one is said in, which four packages above
    // it share, a header held to what can be written as one header and a request made with each of
    // its headers held so, its target held to its normal form, and the special-use names, IANA's
    // registry among them, the length a response announces for its body, and a listing read back by
    // a poll with the cursor it keeps, the ids at its newest time among them, the items fresh to
    // it, a listing read whole, and what it found, its validators held to what a header carries, a
    // URL a service led to held as a named secret, whether a URL carries a login and the URL
    // without it, and an RFC 5322 date as mail writes it; its counts are checked by `bytes`, and
    // its errors are `shared`' `RefusedAt` each with a name of its own. Raised so that a jar sets a
    // cookie in steps a reader can follow: its text, its domain, its prefix and its bounds. Raised
    // for byte ranges: a `Range` and a `Content-Range` read and written, how a whole answers one,
    // and what came back held to what was asked. Raised for the client a request came from as the
    // proxies a server trusts name it, `Forwarded` read as RFC 7239 writes it, and the headers a
    // proxy drops; the addresses and ranges are `ip`'s. Raised for a local API's guard, which holds
    // a request's `Host` and `Origin` to where it listens, and for a session carried on each request
    // of a flow and opened again where one is refused for it. Raised for the GraphQL endpoint beside
    // a REST API, and a form's fields read within bounds, each value a secret. Raised for a form
    // posted in parts, read within its limits and refused by its kind, its byte and its part.
    // Raised for a request held to the hosts its secrets are bound to, a body sealed from a text
    // and a URL written from a bound secret; the hosts and the refusal are `secret`'s. Raised for a
    // base's host past ASCII told from another character, and what it says to write. Raised for the
    // content coding an answer is sent in, weighed by `Accept-Encoding`, its `Vary` and weak `ETag`.
    // Raised near 1,900 for what a server writes beside a body: the security headers with a policy
    // of typed parts, a limit's fields and a route's retirement. Raised near
    // 1,850 for how long an answer is kept, by typed directives that do not contradict, and a
    // request's conditions weighed. Raised for a `Link` read whole, each URL in it shown as one, and
    // for a credential among the sub-protocols of a handshake. Raised for a refused credential as a
    // message. Raised for a date written from the crate's names of the days and months.
    // Raised for the limit and the status a client puts around its own message, and for
    // whether a text is a URI, an IRI, a reference to either or a URI Template.
    // Raised near 1,900 for what each error says.
    // Raised for W3C Trace Context's `traceparent` and `tracestate`, with the ids of a trace and a
    // span. Raised for the set of received headers that are shown, and for a credential told in the
    // value of one. Raised for what a service said quoted after a client's own message, and the
    // sentences every client explains alike.
    http: 40_900,
    // The Public Suffix List, whole, and its lines: near all of it is the list, as the crate's `psl`
    // feature is.
    'http/psl': 39_000,
    // The reader of a calendar's content lines, its events and their times, the writer with its
    // escapes and folds, and what each refusal says; recurrence rules read and walked period by
    // period, the file's own zones, the expansion with its exceptions and overrides, and the
    // VTIMEZONE written from `Intl`'s offsets; alarms read and fired, free/busy answers read and
    // written, and busy times merged, a window's bounds and busy times to the nanosecond. UTF-8 is
    // `shared`', the calendar's counts (a date's days from 1970, a month's days, leap years,
    // weekdays and the 400-year era) `calendar`'s, and the wall clock and the database's zones
    // `schedule`'s. Raised so that a zone's changes, a rule's day parts, a
    // recurring event's times and the years a calendar names, an event's, an alarm's and a
    // free/busy answer's properties and a content line's continuations are each read in steps a
    // reader can follow, and a length read by three patterns, each one a reader can follow.
    // Raised for the id and the
    // arguments of what each refusal says, and the first byte of the line it is on.
    // Raised for the events that are passed over, each with why, and for an answer that is refused
    // where one is or where a bound was met. Raised for a line read by place, and an end told by the
    // clocks of its zone.
    ical: 19_100,
    // Each identifier read past its spaces and separators, with GS1's check and restricted
    // prefixes, the IBAN Registry's length of each of 89 countries, MOD 97-10 and the 11-test, the
    // check of each member state's VAT numbers, birth dates among them, and a phone number read
    // under a plan of dialling; the bytes of UTF-8 a text is and ASCII's capitals are `shared`'.
    // Raised for the id and the arguments of what each refusal says.
    // Raised for the local
    // part of an email address.
    ident: 6_200,
    // The whole reader, each value with its span and each key written twice, the limits it reads
    // within, JSON Pointer read, written and resolved, the compact writer and the one over lines,
    // which keep a stack of their own, and a number read as a span of time in decimal; its bytes
    // are read as text by `bytes`. Raised for editing as the crate edits: the style of a document
    // read as it is read, the six edits planned by path with their limits and their refusals, the
    // changes they are made of, and a session of several. Raised for that session to read its text
    // once, however many edits it makes: a tree of what it read, each part with its length and its
    // lines, which an edit changes in place and which finds a place in it without a scan.
    // Raised for JSON-RPC: a call and a reply written in either version, and each envelope of a
    // request or an answer read strictly, with its flaw, where it is and the id a reply repeats.
    // Raised for a list read item by item, one that cannot be read costing no other.
    json: 14_500,
    // A page's JSON-LD found through `xml`'s HTML reader, its durations and its scripts; JSON,
    // UTF-8 and the units of time are `json`'s, `shared`' and `units`'.
    jsonld: 3_200,
    // The index of a text's lines with its counts in steps, the line ends of either choice, the
    // four measures of a length, and bytes read as UTF-8, UTF-16 or Windows-1252 with the bytes each
    // part was read from; the refusal and the limits are `shared`', as is reading UTF-8. Raised for
    // a text shortened to a limit between graphemes, with an ellipsis, and for the line end a text
    // is written with.
    lines: 3_600,
    // The six files every implementation reads, whole: IANA's subtag registry, CLDR's likely
    // subtags, aliases, and names of languages with the table a name is folded by, and the words
    // of address. They are near 41,300 of it. The code that reads a tag and finds a word is the
    // rest; the characters of a word and a capital's small letter are `unicode`'s. Raised for the
    // id and the arguments of each refusal.
    locale: 46_900,
    // The writer of a message and its attachments, and the SMTP dialogue, all of them its own code.
    // Raised for the id and the arguments of what each refusal says.
    mail: 9_600,
    // Each provider's request written and its answer read, Postmark, Resend, Mailgun, Microsoft
    // Graph, Gmail and Amazon SES, their refusals' kinds, a message sent through APIs in turn, and
    // the Message-ID Resend is asked for; the message is the package's own entry's.
    'mail/vendors': 12_500,
    // A session with its lists, its calls and what it writes of a tool's result, the lines of
    // stdio, and streamable HTTP's gate, ids and stream; JSON-RPC is `json`'s, a schema's check
    // `schema`'s, a media type `http`'s and an event's frame `sse`'s. Raised for the id and the
    // arguments of what each refusal says.
    mcp: 12_700,
    // Two maps merged by their keys with the judge of values of JSON, and two texts by their
    // lines: the shortest difference of each side from the base, the two woven into parts, and a
    // conflict written between markers; the order of the keys and a limit's count are `shared`'.
    merge: 2_800,
    // Both syntaxes read and written byte for byte as the Rust crate does, the rounding of a number
    // as ICU4X rounds it, gettext's Plural-Forms, and CLDR's rules for every language with the
    // samples of each category.
    // Raised for a message written as a pseudo-localised one: the two tables of accented letters,
    // the escapes of both syntaxes, the bounds of its options, and the segments, conditions and
    // names of a plain message of Laravel. Raised by 300 for a text written around the ranges it
    // keeps: each held to the characters it is between, and the tags of what is between them.
    // Raised for the id and the arguments of what each refusal says and is explained by, and of what
    // should be where a syntax error is. Raised for how each locale writes a number and a list,
    // which locales.txt carries from ICU4X's data, the dates Intl writes, and the line each error
    // is on: where a message's lines start, counted once.
    messageformat: 34_300,
    // The distance of two names counted by code point and the budget it is held to, and a name
    // split into its words and joined in each casing; ASCII's case and half a character are
    // `shared`'. Raised near 40 for a budget whose share of the length adds to its fewest.
    named: 1_200,
    // Every grant, a device's codes and its polling, a revocation, the answers read, PKCE,
    // discovery and a JWK signer, which signs through `crypto-rustcrypto`; the vendors' entry is
    // `oauth/vendors`. Raised for the bound credentials of a form, which hold its request to their
    // hosts, near 70 of it. Raised for a provider's keys fetched and kept, near 1,600 of it: when a
    // set is due, who waits, and an answer's `Cache-Control`; a key is read by `crypto`. Raised for the
    // access tokens an API takes, near 3,300 of it: a JWT's claims held to RFC 9068, an opaque
    // token's introspection kept, the kinds each is refused by, an API's metadata and its challenge.
    // Raised for the form an issuer writes its tokens in, near 900 of it: where each claim is, and the
    // claims that tell nobody an access token from an ID token. And for the refusals that are kept and
    // what an issuer's tokens start with, near 360 of it.
    oauth: 14_260,
    // The endpoints of the Microsoft identity platform in each of its clouds, a tenant checked
    // before it is written into a path, and Google's token endpoint, issuer and lifetimes. Raised
    // for the forges' endpoints and an instance's base, near 700 of it. Raised for the forms of four
    // vendors' access tokens, near 1,000 of it, most of it the form they are written in. Raised
    // near 2,500 for what GitLab says of a token, which brings the readers of an answer and of a
    // refusal, which `oauth` holds too, and for the endpoints of a device and a revocation.
    'oauth/vendors': 6_200,
    // The check of an ID token with its nine algorithms, the hashes of what was issued with it and
    // the patterns of its claims, its screen with no key, what it hands the wasm module, and the
    // words of each refusal; a token and its keys are read by `crypto`, and signatures checked by
    // `crypto-rustcrypto`. What a token is read through is `openid/token`.
    openid: 4_400,
    // How a token is read, which `webhook` reads its own through: a key set, a token within its
    // bound, its signature, its times and its claims, JSON in which no object names a key twice,
    // the instants the Rust crate's clock names, and the `IdToken` of a token a module checked,
    // which brings the token and what hands the module its work.
    'openid/token': 2_400,
    // A pace of a rate and a budget, a cap on requests at once, an allowance in the caller's units,
    // a retry that reads the waits an answer names, its body's through `json`, and a breaker kept
    // through a store; the bucket, the backoff and the breaker are `backoff`'s. Raised for a request
    // given up by its signal: a wait that ends with its reason, and a turn or a place given back.
    // Raised for the id and the arguments of what each refusal says and how it is explained.
    // Raised near 800 for a
    // failure that says its message, and what decides one and gives a retry up.
    pace: 6_600,
    // A list with the sums of its rows' heights and what is drawn of it, tabs, a dialog, a field, a
    // notice, the plan of the focus, an answer asked for while a person types, and the guard over a
    // text that is not saved. Raised for the mark of a list: the rows that were in view read, and a
    // list made anew brought back to them, once what was kept is found to be a mark.
    parts: 6_200,
    // With `Retry`, whose waits are `backoff`'s; the withholder it re-exports is `secret`'s. Raised
    // for a document's extension members: the names a document writes itself, a name, a count, a
    // length and a depth each held to its bound, and the sentence of each of the seven refusals,
    // which is most of it; the trim and UTF-8 are `shared`'. Raised for a
    // problem made of messages, and what they say written into its document, and for the id each sentence
    // here has beside it, and for what a problem says beyond its explanation: its state, its remedies,
    // the steps of the work it ended, and each of them told in another language.
    problem: 4_400,
    // What a text is: the readers of an address, a media type, a path, a number, the patterns of
    // printf and of a date in three families of letters, a regular expression's constructs, class
    // names and an identifier's style, each over code units or characters, and the count of letters
    // that makes prose; a URL is `url`'s, a name's words `named`'s, white space `shared`', and a
    // letter and a digit of any script `unicode`'s.
    prose: 4_100,
    // With what it hands the wasm module, how it puts the module's answers back together, its own
    // code for each part, which answers where no module is, the values learned, where each marker
    // stands in the text it was given, and how much of a run of text an IBAN or a BSN is; the length
    // of each country's IBAN and the sums are `ident`'s. Raised for what a redactor leaves: a
    // secret's name where the references say it lives, and a value handed that stands alone.
    // Raised for a marker drawn from its value: the HMAC over `shared`' SHA-256, what it is drawn
    // from, and the scan that says which rule found a secret and where. Raised near 150 for the lines
    // of a key's body that a stream holds for an end still to come. Raised for a value handed and
    // the marker key taken as a Secret or a text, and any other shape refused. Raised near 2,500 for
    // a known value read escaped, and near 8,700 for a value followed past its line: a string, a
    // here-document, a list, an anchor and a command glued to it, as a shell and YAML read them.
    // Raised near 500 for a gate that reads UTF-16, quoted-printable and what is broken over lines.
    // Raised near 1,100 for a secret a document folds, found by the gate in every encoding it reads and
    // in a text that is read from escapes alone.
    redact: 35_400,
    // A message with its arguments, the JSON it leaves as, and how English writes a number, a length
    // of time, a size and a list; a text in quotes and a count with its unit are `shared`'.
    // Raised for what was said with each text in it held, and with no value. Raised for a length
    // of time in its largest whole unit, and a phrase, the application's own words. Raised for the
    // error every component's error extends, and the lists of kinds and their sentences it is made
    // with.
    // Raised near 500 for what several packages say alike, said by this package's messages.
    said: 2_600,
    // Cron and quiet hours, a wall clock as seconds, and each zone read through `Intl`, which
    // answers offsets alone, so the instant a skipped time jumps to is searched for, and a wall
    // clock checked to be a time the calendar has; a date's days from 1970 and a leap year are
    // `calendar`'s.
    // Raised for quiet hours on chosen days of the week: days read and written, parts joined on
    // the wall clock around the week, and the stretches placed day by day and joined again where
    // the clocks bring two together. Raised for the id and the arguments of what a refusal says.
    schedule: 5_200,
    // A schema read, checked against and read into types: the index of every schema and the names
    // it is reached by, each keyword read, the checker with its decimals, the linear-time pattern
    // machine with its reader and classes, the model of types and its comparison. JSON, the pointer
    // and the reference's resolution are `json`'s and `http`'s. Raised for the walk that finds every
    // place a value is off: each place linked to the one it is in and written as a pointer once it
    // is off, the work of each spent, and the count of places it stops past. Raised for the id and
    // the arguments of what each refusal says.
    // Raised near 2,300 for a keyword that
    // marks a secret, a field's default, a comparison of untagged options, and which limit was passed.
    schema: 16_900,
    // The formats asserted where a caller asks: the grammars of durations, mailboxes and pointers,
    // host names in any script by their labels, and the pattern machine again for `regex`; a label
    // and its tables are `idna`'s, Punycode `shared`'s and the addresses `ip`'s, the grammar of a
    // moment `calendar`'s and of a reference and a template `http`'s.
    // Raised for the three formats a text is asked for without a schema.
    'schema/formats': 5_400,
    // With the withholder, which takes credentials and JWTs out of another service's words, the
    // JWT by the one rule the crate writes, and cuts an excerpt of them once they are withheld, and
    // known secrets taken out of a text, the longest first; its count is held to be one by `bytes`.
    // Raised for the hosts a secret is bound to: a host read in the form it is matched in, a
    // binding narrowed and judged, and the refusal and its sentences; the grammar of a name is
    // `shared`', what an A-label writes `idna`'s and an address `ip`'s.
    // Raised for what a word is read by, Unicode's Alphabetic and Lowercase and its numbers, whose
    // tables are `unicode`'s.
    // Raised for the id and the arguments of each refusal, and for a message kept with every
    // credential in it withheld.
    // Raised for a whole text made one secret, and what is made from it, held to the text's hosts.
    // Raised for a path held alone and for a URL written without its scheme, each shown without
    // what a credential may be in, and for the endings a credential's name has.
    // Raised for a path read by what it stands for, and for a key told from a name by its pieces.
    // Raised for the logins of a long text found by looking at it once, and for three lists: a
    // credential's names, the words before a commit, and what each vendor's keys open with.
    // Raised for a strict reading, which withholds what only may be a credential.
    // Raised for the fragment and the query of an address, each read as a path, a key or prose.
    // Raised for the query of a path alone, which is withheld in prose where it asks a key.
    secret: 9_300,
    // A session's id drawn and the key it is kept under, the limits of its standing, and the check
    // of where a request was sent from; base64url is `crypto`'s, SHA-256 and UTF-8 `shared`', and an
    // origin's reading `http`'s. Raised for the module it hands its ids, standing and check to,
    // and the refusal where a package requires it and none is given. Raised for the id of what each
    // refusal says.
    session: 3_300,
    // With SHA-256, which a package that needs a digest at once takes from here, ASCII's case both
    // ways, where bytes stop being UTF-8, and JSON somebody else wrote read as serde_json reads it,
    // its integers exact where asked, a text cut after its first characters, the bytes of UTF-8 a
    // character takes, the bytes and the depth every reader's limits hold, the moments a timestamp
    // holds and a date's seconds within them, an instant to the nanosecond cut to its seconds and
    // to a date, Unicode's white space
    // and any characters named trimmed a character at a time, a text cut at its first separator, a
    // reader's refusal at a byte and on its line, and the host's source of random bytes.
    // Raised to hold what the packages share, and for the XML reader the readers of a format
    // written in it share, near 2,000 of it. It holds too what the packages each wrote again: two
    // texts ordered by their bytes, the bounds of Rust's 64-bit integers, a
    // word of 32 or 64 bits turned and a number halved, XML's named entities, and a line counted
    // from bytes under either choice of line ends. Raised for the one grammar of a host's name,
    // which http, crypto, webauthn and mail share, and for what each of its faults says, which
    // http and secret share, and for Punycode, near 900 of it, which schema and secret share, and
    // for the line end a text is written with.
    // Raised near 500 for what the editors of a file of lines share: a byte's line and column, the
    // bytes a string's places are at, the line end a file keeps and a line's indentation. Raised near
    // 500 for the characters XML's names are made of and where each part of an element is written.
    // Raised for the JSON object in which no name is written twice. Raised near 500 for a reader of
    // JSON of its own, which reads a document once. Raised for a list grown, its largest and
    // smallest number and the text of its code points, an item at a time. Raised for the
    // characters `{:?}` writes as their escape, the unicode crate's table, which `shared` holds
    // a copy of itself, since it reads no other package. Raised for each text the crate's XML
    // reader refuses, and the lenient one.
    shared: 13_500,
    // The keys a shortcut is, read, written and held against each other, who keeps them already, the
    // list with its scopes and the sequence under way, and the words of each key and punctuation
    // mark for the help, near 900 of it. Raised for what the number pad's signs and the keys a
    // keyboard of the United States has not write.
    shortcuts: 4_700,
    // Text written so a terminal shows what it is. Raised for text held to a terminal's width, the
    // cut and the wrapping; how many columns a character takes and the clusters are `unicode`'s.
    shown: 1_900,
    // A WebSocket's frames read and written as the Rust crate does, with UTF-8 checked as a text
    // arrives, where a handshake's URL leads, a dial and what a handshake cannot send; a header is
    // judged by `http`'s request, and addresses are `ip`'s. Raised for a handshake and a dial held
    // to the hosts a secret is bound to, near 130 of it; the judgement is `http`'s and `secret`'s.
    // Raised for the id and the arguments of what each refusal says.
    socket: 4_900,
    // The parser fed in any chunks, the frame writer and the reconnect state. Raised for the id and
    // the arguments of what each refusal says.
    sse: 2_400,
    // Every format read by its own code, which answers where no module is, beside what it hands the
    // wasm module.
    statement: 17_000,
    // A marker written and read, its check, and the places of each name; UTF-8 and the white space
    // around a text are `shared`'.
    textmark: 1_900,
    // The form of a token read and written as the Rust crate does, the ring of keys and the claims;
    // its signatures are made and checked by `crypto-rustcrypto`, and SHA-256 is `shared`'. Raised
    // for one-time codes: their draw, the HMAC kept of each and the check of one presented, and
    // for the module it hands its tokens and codes to, and the refusal where it is required. Raised
    // for TOTP: its secret read and written in base32, a code's truncation and the window it is
    // checked over, the bound of a step taken, and what it hands the module. Raised for what a JWT is
    // held to: its issuer and its audience, a list among them, its times whole and within bounds, and
    // what each of those refusals says; the JWS and the JSON are `crypto`'s. Raised for the address an
    // authenticator app reads a TOTP secret from, and what refuses a name in it. Raised for the
    // standards' types of JWT that no purpose names. Raised for the id and the arguments of what
    // each refusal says.
    // Raised for the instants the module is handed, a date past them all among them.
    token: 8_300,
    // A TOML reader's refusal read at its setting through the file's structure, near 2,000 of it,
    // a setting a program refuses found from its key path by the same reading, and the sentence
    // that says how to put each of their reasons right; and TOML edited in place, the rest of
    // it: the file's whole structure read as a TOML reader reads it, its tables, keys, strings,
    // arrays and inline tables with where each is written and each refusal of it, the edits of
    // json's session, a value set or put with a key added where a person would write it, a key
    // inserted, renamed or taken out, a table written in braces wherever it goes, a comment
    // written above the line that names a path, and what a file answers of a path: its keys, an
    // array's length and the bytes a value is written in. Its error and its limits are its own.
    // Raised for how a value written without quotes is spelt, a number, a date or a time.
    // Raised for the id and the arguments of what each refusal says. Raised for a text of several
    // lines kept over lines in three quotes.
    // Raised for a splice's refusal of the file it takes from. Raised for the id of each sentence
    // that says how to put a file right.
    toml: 12_900,
    // A tracer, a meter and a logger with their queues and limits, OTLP written in JSON and in
    // protobuf with gRPC's framing, Prometheus' text, and each attribute through the caller's
    // redactor; W3C Trace Context is `http`'s, the clock and the random bytes are `clock`'s and
    // `shared`', and the address of a collector a secret of `secret`'s. Raised for a list of values,
    // held, cut and written in each of the three forms, and for the bytes the records held take.
    // Raised for the id and the arguments of what each refusal says.
    trace: 12_500,
    // Every table of Unicode's the packages read, the crate's own, near 55,000 of it, near 44,000
    // of that the two IDNA reads, with the readers of a set and of a character's kind, the classes,
    // a capital's small letter, the rules of a grapheme cluster and the columns of a text.
    unicode: 59_000,
    // Sizes read and written in whole numbers as `bigint`, each unit and each refusal's words,
    // lengths of time and rates with theirs, near 800 of it, and a number of a unit read in decimal
    // to the nanosecond, its size told by where its first digit stands before it is multiplied a
    // digit at a time, and nanoseconds turned into milliseconds and seconds and written without an
    // exponent.
    // Raised for a duration as ISO 8601 writes one, and a decimal one within its bound.
    units: 3_700,
    // The URL Standard's parser, state for state as the crate's: its eighteen states, the hosts of
    // each kind with the IPv4 and IPv6 readers and writer, the percent-encode sets, each part's
    // place in the text, the origin and the id of each refusal. A host past ASCII is read by
    // `idna`, an escape written by `encoding`, and its login redacted through `secret`.
    url: 5_600,
    // A bot's title read into its package and its two versions, and a bot's commit message into
    // every package it bumps and which of its text and its metadata block says so, each form as the
    // Rust crate reads it, with what it leaves out counted, the packages only a list or a table
    // names among it; a pattern a configuration writes for a title, with its five refusals' words,
    // and the size of a bump read from plain numbers; a text's length in UTF-8 is `shared`', and a
    // pattern is matched as a glob by `glob`.
    version: 4_700,
    // With what it hands the wasm module, the Bot Framework's token with its two clouds and the
    // keys of a set endorsed for a channel, and the signer; an ID token is checked, and a token
    // read, by `openid`, a token and its keys by `crypto`, and signatures made and checked by
    // `crypto-rustcrypto`. Raised for the id and the arguments of each refusal.
    // Raised for the module each delivery was verified by, kept with it.
    webhook: 8_900,
    // A relying party's configuration, each setting read as what it is, its options and
    // ceremonies, the client data, the authenticator data and the attestation object checked in
    // the crate's order, each attestation format with a TPM's structures and an Android key's
    // description read, a compound one's statements each checked, Google's status list of Android
    // keys read and held to a chain, an Android key's description read by itself, App Attest's
    // attestations and assertions checked in Apple's order with Apple's root held in base64 and an
    // app's key written and read, each check of metadata a caller does without, and each refusal's
    // words and explanation, and the models taken with the metadata FIDO lists them in, its root held
    // in base64, fetched and checked against its certificates' lists; CBOR, keys, certificates,
    // chains and signatures are `cbor`'s, `crypto`'s and `crypto-rustcrypto`'s, and the JSON is read
    // by `bytes`.
    // Raised for the id of what each refusal says and is explained by; for a factory's certificates
    // past their end; and for Google's ML-DSA-87 root, whose key and signature are near 7,600 of it.
    webauthn: 37_300,
    // The request of a push, its endpoint and the JSON of a subscription read as the Rust crate
    // reads them, and the answer; the token and the seal are `crypto`'s and `crypto-rustcrypto`'s,
    // and the JSON is read by `bytes`. Raised for the id and the arguments of what each refusal says
    // and is explained by.
    // Raised for the push service an endpoint is at.
    webpush: 4_000,
    // HTML read as the `xml` crate's HTML reader reads it, near 5,000, the names HTML gives
    // characters, near 13,000, and HtmlEscape; UTF-8 and the refusal are `bytes`' and `lines`'.
    xml: 20_500,
    // The scanner and the parser of the whole syntax, written again so that every text is read and
    // refused as the Rust crate's parser reads it, the reader of the core schema's values, and the
    // edit that writes one scalar at a path, a literal block as a block, and a key added after a
    // block that keeps its line ends without adding one to it, and the options, held to their
    // count when they are made. Raised for an item of a sequence added and taken out, with the text
    // held to the old one event for event.
    // Raised near 1,500 for an edit that writes
    // sequences, mappings and tagged scalars, puts a key at an index, and makes a collection of a null.
    yaml: 19_000,
};

const here = join(import.meta.dirname, '..');

// The components named on the command line, each with every entry it exports, or every one, each
// by its name in `BUDGETS`: a subpath is an entry a caller imports alone, so it is held to a budget
// of its own.
const asked = process.argv.slice(2);
const chosen = components
    .filter((one) => asked.length === 0 || asked.includes(one))
    .flatMap((one) =>
        entriesOf(one).map(([path, source]): [string, string] => [`${one}${path}`, source]),
    );
// Built side by side, and told in the order they were named.
const sizes = await Promise.all(chosen.map(([, source]) => sizeOf(source)));
for (const [at, [entry]] of chosen.entries()) {
    const size = sizes[at] ?? 0;
    const budget = BUDGETS[entry] ?? 0;
    console.log(`${entry}: ${size} bytes gzipped, of ${budget}`);
    if (size > budget) {
        process.exitCode = 1;
    }
}

/** What the entry built from `source`, a path under the packages, adds to a bundle, gzipped. */
async function sizeOf(source: string): Promise<number> {
    const bundle = await build({
        entryPoints: [join(here, source)],
        bundle: true,
        minify: true,
        format: 'esm',
        platform: 'neutral',
        // What another package adds is counted against that package's budget.
        external: ['@nightworksio/*'],
        write: false,
    });
    return gzipSync(bundle.outputFiles[0]?.contents ?? '').length;
}
