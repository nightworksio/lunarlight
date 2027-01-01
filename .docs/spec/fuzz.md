# Lunarlight — specification, the fuzz targets

Part of [SPEC.md](../../SPEC.md), whose section 4 says how the targets
are run and what counts as a finding. They are the workspace `fuzz/`.

Every night runs each of them for two minutes, dealt over the shards of
`fuzz.yml`, and is red where one was not reached. `test_fuzz.py` fails once a
new target no longer fits its shard. Each shard keeps the inputs of its own
targets for the next night.

This is what each target holds:

- `redact::Stream` against `Redactor::text` wherever the input is cut,
  writing one marker and drawing each from its value, and a scan's places
  in order and within the text.
- Every `statement` reader.
- `webhook::verify` over every vendor of the catalogue in one target.
- `openid_check`: a token the target signed held by `openid`'s rules to
  every rule, the screen with no key taking every token the check takes, and
  one checked against another key of the same name refused.
- `egress::outward::literal`.
- `egress_tunnel`: any bytes read as a request for a `CONNECT` tunnel, every
  tunnel read again from its head alone and judged without waiting, one to the
  host's own address refused in any spelling, every refusal answered with
  its status and its sentence alone, and none read without the login where
  one is asked for.
- `unicode_graphemes`: the ends of any text's grapheme clusters rising to its
  length, none between a CR and its LF, and a text cut where a cluster ends
  read as its two parts are.
- `ip_read`: any text read as an address and as a range, each written back and
  read as itself, and every range around an address holding it.
- `ident_phone`: any text read as a phone number under any plan of dialling,
  every number within E.164's bound and read again as itself, and every
  refusal by the kind its text calls for.
- `lines_decode`: any bytes read as text with each of `lines`' choices, the
  text the bytes in the encoding it names and each refusal at a byte within
  them.
- `csv_read`: any bytes read with each of `csv`'s choices, every table written
  back and read as itself, its guards taken off.
- `exposition_read`: any bytes read as either text of metrics within its
  limits and small ones, and every text read written back and read again.
- `promql_answer`: any text read as a query, and one that is read answered
  over a small store about one moment and over a range, within small limits.
- `merge_laws`: any three maps and any three texts merged, each merge held to
  the laws of one: a thing over itself is itself, a change one side alone
  makes survives, and the sides swapped swap the sides of its conflicts.
- `directive_read`: any text read as a directive for any tool, and any
  comments resolved, each reach within the file and every region ended at most
  once.
- `gitconfig_read`: any text read as a git config within its limits and a
  small one, every setting reached again by its name, every include put in its
  place and a remote's URL read for where it points.
- `tar_read`: any bytes read as a tar archive within its limits and small
  ones, every path below its directory and every bound held, and entries
  written as an archive, read as themselves and, changed, as any bytes.
- `claim_read`: any bytes read as a claim's file, each that is one written
  back as the same bytes, and any claims watched, none of them silent before
  its own lifetime was slept through.
- `daemon_write`: any program's definition written for each manager, a unit's
  command line read back as its words with no line but its own, the others
  read as XML, and any bytes read as what a manager said.
- `gzip_read`: any bytes read as gzip within its limits and small ones, no
  more read out than a bound gives, the same whole, a bit at a time and in
  pieces cut anywhere, and a member packed from any bytes, read as them
  and, changed, as any bytes.
- `gzip_write`: any pieces, flushed anywhere, written as gzip and read again
  as what went in, the same however they were cut and no longer than the
  writer says.
- `ical_read`: any bytes read as calendars within their limits, every
  calendar, event and free/busy answer written back and read as itself, a
  refusal on a line the bytes have, and a year's occurrences, alarms and busy
  times each within their bounds and the window.
- `chat_post`: any post written for each vendor, the request of every message
  within the vendor's bounds, Discord and Matrix pinging exactly whom the post
  names, one message where the target cuts to one, and a webhook's URL shown
  by its origin alone, and any answer read.
- `chat_inbox`: any bytes read as a delivery of Slack, Discord, Matrix and
  Teams, each vouched for by a delivery the target signed and verified, a
  token presented, or a token the Bot Framework's rules took, and refused as
  `unvouched` where another service's delivery vouches for it, and as the
  payload of a Socket Mode envelope, which Slack's inbox alone reads.
- `backoff_breaker`: a breaker read from any JSON a store holds and taken
  through any run of admissions and settlings, written back as JSON that reads
  as itself, and no trial let through while another's hold has not run out.
- `cbor_read`: any bytes read as RFC 8949's deterministic CBOR, a refusal at a byte
  within them, and what is read written again as the input byte for byte.
- `units_read`: any text read as a size, a length of time and a rate, each
  written back and read as itself, and each refusal by the kind its text calls
  for.
- Five of `markdown`: `parse` in every combination of its options, front
  matter read and one field written back, `chat` over every kind of profile, a
  text cut into parts that each fit, and HTML read into its four forms, the
  flattened text the text wherever that is not refused.
- Six of `json`: `parse` and `strict::unique` against `serde_json`; every
  edit read again; any text read as JSON-RPC requests and answers, each refusal
  answered to its id and each request written again reading as itself;
  `json_canonical`, the canonical text the same when it is read and written
  again, and of the value that was read; `json_pointer`, any text read as a
  pointer where RFC 6901 says so, and every value found by its own; and
  `json_write`, a document's values made anew, written compact and laid out.
- Two of `xml`: `xml_parse`, any text read with each of its options as XML and
  as HTML, every part where it says, a text and a value written again through
  `Escape` reading as they said, and any text escaped reading back as itself,
  and `xml_read`, the events end to end within the depth, an error given
  again, `parse` of the same mind, and any element read whole.
- Four of `messageformat`: `messageformat_parse`, both syntaxes read, checked
  and written, `messageformat_plural_forms`, the `Plural-Forms` reader alone
  and in a PO header, `messageformat_placeholders`, every syntax, each
  placeholder read back alone from its own bytes, and compared, and
  `messageformat_pseudo`, one written pseudo-localised and read back.
- Two of `locale`: `locale_read` over every reader and a name in any
  spelling read by the system told, and `locale_address`, each word of
  address in any text read back alone.
- `catalog_read`: any files read as a catalog within its limits and small
  ones, each refusal at a line of a file and quoting nothing of it, and a
  catalog put into a language and written as code only where nothing is a fault.
- `codegen_files`: the types of any schema written in every language, the same
  each time, each file with a path of its own and nothing hidden in it; and any
  text as a literal, a property, a name and a comment, the first two read back
  as it.
- `calendar_date`: any date and any count of days, each counted as the other,
  the days after one another, and RFC 3339's texts by the same calendar.
- `re2_rust`: any text read as an expression of Go's, what is written of it
  compiled exactly where it is read, no longer than the text allows, and a
  quoted text written as itself.
- `encoding_decode`: any text read in each spelling of base64 and hexadecimal,
  written back as itself, and any bytes percent-encoded and read back.
- `bytes_read`: any bytes read from the front by any reads, none taking what
  does not fit, and digits read as a number within any bound.
- `session_read`: a session's id and key, and where a request says it was sent
  from, another site's changing nothing whatever token it carries.
- `signin_carried`: a bearer token and a request's site, read from any headers
  and body before anyone is signed in.
- `store_page`: any text read as a cursor, an item's name and an instant, each
  of one spelling, and as SQL, every statement a part of it.
- `sql_page`: any text refused as a page's cursor, and the cursor of any values
  read back for its own query alone, and not with a character changed.
- `moth_route`: any request through the router to a path's segments, a query, a
  form and JSON, none of them answered with a failure of the application's.
- `contract_openapi`: any text read as an OpenAPI document, this crate's own
  and another writer's, and what was read written the same once read back.
- `cassette_read`: any text read as a cassette, written the same once read back.
- `pace_hint`: a wait and a refusal for a rate limit, read from any body.
- `files_below`: any text read as a path below a directory, none climbing out
  of it, and each read again as itself.
- `spa_list`, `problem_index` and `shortcuts_read`: a build's list of files, a
  project's index of its errors and a shortcut's keys, each the one written.
- `prose_kind`: any text told what it is under any thresholds, the same
  however often it is asked and for the bytes it reads alone, with and without
  the white space around them, the thresholds deciding between prose and other
  alone.
- Three of `http`: `http_challenge` over `WWW-Authenticate`; `http_host`, any
  text held to the host-name grammar and to the special-use names it ends in;
  and `http_fields`, a cookie and a jar, a `Link`, a structured field, a
  range, a media type, a path template, a form, an escape and a reference,
  each within its bounds and what its writer writes read back as itself.
- Two of `yaml`: `yaml_read` within its bounds however its aliases multiply,
  and `yaml_edit`, every `set`, `put` and edit of an item read again
  holding what it wrote with every other value as it was.
- `glob_match` against a matcher worked out from the definition, and what each
  wildcard took exactly where the path matches, each in its place and in
  order, written back by `fill` as the path itself.
- `sse_feed` cut into chunks anywhere.
- `socket_frames`: any bytes a server sends read as WebSocket frames the same
  however they are cut, no message past its bound and nothing after a close or
  a fault, and a frame written read back as itself.
- `version_read`: its order is an order, a bump read from any title is read
  again from it written back, and what any pattern takes out of any title is
  runs of it.
- `schedule_read`: an expression and a window read from any text, with their
  instants and stretches, on zones whose clocks change.
- `feed::read`.
- `hls_read`: any playlist read, its addresses where they say, and every
  rewrite read back.
- Every key reader of `crypto` with its keys written back and read again.
- `crypto_lists`: a certificate revocation list, read from any bytes, and
  a chain held to it, refused by its kind and never taken where no list
  answers.
- `crypto_names`: the names any certificate bears and the name constraints of
  any authority read, each name held to them, and several let through only
  where each alone is.
- `crypto_pkcs12`: any bytes read as a PKCS#12 bundle within its bounds, and
  as what one holds past a MAC that holds, its key's own certificate first.
- Two of `signature`: the `Signature-Input` reader of RFC 9421, and the Cavage
  draft's `Signature` header.
- `oauth_read`: a token endpoint's answer, a device's codes, a polling's wait,
  a revocation and a server's metadata from any status and body; and a
  provider's keys from any `Cache-Control` and body, asked for once at one
  instant whichever are wanted, kept within the least and the most, and none
  given but the one that is named and fits. The same bytes are read as an
  API's metadata, an introspection's answer and an access token's claims.
- `codeowners_read`: a file as each forge reads it, and the owners of any
  path.
- `crawl_read`: any text read as a robots.txt within its bounds, every path
  answered by a rule the file has, and any bytes read as a sitemap and written
  back as its entries.
- `jsonld_read`: any text read as a page within its bounds, every block and
  node where the page and the options put it, any duration read written back
  as itself, and any JSON written into a script found again as the one block
  of its element.
- `oci_reference`: an image reference, a digest and a platform read and
  written back.
- Three of `mail`: `mail_reply`, a server's replies however the bytes are cut,
  and a delivery over a connection that sends them, which ends, says `QUIT`
  last and writes no secret before TLS, `mail_address`, an address, a mailbox,
  a message id and an attachment's name and type written so that each reads
  back as itself, and `mail_vendors`, any answer of each provider with any
  status.
- Three of `mcp`: `mcp_receive`, any messages in any order against what a
  session promises, `mcp_stdio`, the lines of an input however it is cut, and
  `mcp_http`, any request judged, a post with no session answered, and any
  id and stream state read.
- Two of `gateway`: `gateway_discord` and `gateway_slack`, any frame, close
  and time in any order against what a session promises, and the session
  driven over sockets that receive them.
- `browser_shots`: any frame, close and time in any order in both protocols
  against what a run promises of what it sends, of its steps and of each page
  with its marked texts, and the run driven over a socket.
- `textmark_read`: any text read, every range within it and on its characters
  and nothing of a marker left in what is plain, and a text marked by any name
  read back with that name around what it was.
- `activitypub_read`: any document another server sends.
- `forge_read`: any answer to any of a forge's calls.
- `forge_event`: any headers and body read as a forge's delivery within its
  limits, a push listing no more commits than are read.
- `config_edit`: a `.env`, an INI and a PHP file read back as themselves, a
  value set read back with every other setting as it was, a region put and
  taken out, a marked file the caller's until a byte of it changes, and a
  value set at a path of JSON or XML read back.
- `toml_edit`: a TOML file read back as itself, a value put read back with
  every other setting as it was, a value renamed and taken out, every value
  where the file says it is written, any text written as a string that reads
  back, and any byte of any text read as where a TOML reader refused it.
- Two of `llm`: `llm_read`, any answer of each provider with any status,
  anything a host's binding hands back or throws, and any decision of
  TypeSafe's, an answer that meets its schema or its questions or a refusal of
  what came back, and `llm_schema`, any JSON as a schema, written again as
  itself, and any answer checked against one it took.
- `translate_read`: any answer of each translation service with any status, a
  translation of each text with its kept parts as written or a refusal of what
  came back, and any answer to a glossary's request.
- `schema_check`: any text read as a JSON Schema, refused only for what a
  schema can be and at a place of it, any value held to one it took and found
  off it at a keyword it has within the value's bytes, the same twice, and the
  types read from it changing nothing compared with themselves.
- `token_read`: a text nobody signed read against a ring of keys it cannot
  sign with, and a token minted from any purpose, life, subject, id and
  time read back as the same claims and hash.
- `webpush_read`: any endpoint, subscription and push service's answer, and
  the request of any message, held to what a push service takes.
- `webauthn_read`: any authenticator data, attestation object, response,
  ceremony, record and configuration read within bounds, and any registration
  and sign-in made of them checked against a verifier that takes every
  signature, by a relying party that takes every format too, a counter never
  going down, and App Attest's configuration, stored key, attestation and
  assertion, a key read back as itself, one attested of the id asked for and
  one asserted with its counter gone up, and Android's key attestation's
  configuration and chain, a key taken made for an app taken at a level
  taken, a list of models read back as itself, and metadata, taken for none
  whose certificates no revocation list answers for.
- `sigstore_check`: any trusted root, bundle and cosign annotations, and any
  bytes as each part of a published bundle, checked against a verifier that
  takes every signature: what is taken was signed by the identity expected,
  at a time known and not after now.
- `tuf_renew`: any change to each file of a published TUF repository, against
  a verifier that takes every signature: no root is gone back from, and a
  target that is answered was published, unless the file that lists it is the
  one changed.
- `aws_read`: any answer of Secrets Manager read with its named values, a
  secret's value never shown, any listing of a bucket's keys, going on after
  its last name, any event read as a request of Lambda's payload 2.0, written
  again and read as itself, and any body written as a response and read back.
- `registry_read`: any answer of each registry to a package's versions, read
  back or not, its branches and a namespace's listing, each request below the
  API and what is found within its bounds.
- `ci_read`: any workflow, action file, `uses:`, ID token held or answered,
  and answer of GitHub Actions' results service, a token never shown by a
  refusal.
- `url_parse`: any text read as a URL, and another against it, what is read
  written one way and read again as itself, each part where its place says and
  a login never shown.
- `idna_to_ascii`: any text written in ASCII and in Unicode under any options
  of UTS #46, each read again as itself, held to a host name's grammar under
  any rules, and read as an A-label, as Punycode and into NFC.
- `trace_context`: any `traceparent`, `tracestate` and headers of a request, a
  context written back and carried on read as itself, a value of the state
  never shown, and a gRPC answer's message and status.
- `cloudevents_read`: any bytes read as an event, a batch and a message
  within its limits and small ones, every event read written in each mode
  and read as itself, and every refusal naming an attribute and no value.
- `facts_read`: any text read as Blade, PHP, Vue, JavaScript and TypeScript,
  every location within the source between two characters, on its line and at
  its column, every fact that names another naming one that is there, and every
  directive of a tool on a fact that starts where it covers.
