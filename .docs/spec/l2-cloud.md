# Lunarlight — specification, L2 engines that speak to clouds and registries

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines whose
work is the requests and answers of a cloud's services and of the
registries images and packages are published to; the others are in
[L2 engines](l2.md), which lists every page of the layer.

## L2 `lunarlight-aws` (+ `lunarlight-aws-lambda`) (Rust only)

- A key bound to hosts signs for those hosts alone: `Signer::sign` and
  `presign` refuse a request to another as `Error::Misdirected`, and
  `Signer::misdirected` names the secret and the host. The signature is
  bound to nothing, the id and the session token travel bound as they
  were, and a presigned URL is free to hand on.
- AWS Signature Version 4 over any `lunarlight_http::Request`, so a crate
  that reaches an AWS service through any `Http` needs no SDK. A `Signer`
  signs for one service in one region, under the `Rules` that service
  reads, and hands over the `Signature` with each step it is made from.
- The signature is a `Secret` named `SIGNATURE`, `X-Amz-Signature`, the
  name AWS gives it in a presigned URL's query, wherever it is written, in
  `Authorization` or in a URL, so a caller holds it by that name.
- `Signer::presign` makes a URL signed in its query, which holds for the
  time a `Presign` names, from a second to seven days (`MOST_EXPIRES`),
  for whoever sends it without the keys. S3 signs no body in one
  (`Presign::unsigned_payload`). The key's id, the token and the signature
  are the URL's secrets, and the request shows none of them. `X-Amz-`
  parameters a URL already holds are left as they are, so a URL is
  presigned once.
- `Unkeyed`, a signer with no keys, made for a service in a region or
  from a `Signer` (`Signer::unkeyed`), writes what `sign` and `presign`
  write as a `Preview` of the method, the URL and the headers with every
  credential left empty: the key's id, the session token where the
  credentials are temporary, and the signature, and any secret the
  request held. It is no `Request`, so no `Http` sends it, and is refused
  what the signer is refused; `Signer::new` still refuses an empty key's
  id.
- `Credentials`, every part a `Secret`, read by the names the AWS SDKs read
  them by.
- `Provide`, a port that answers the credentials to sign with, each
  `Dated` with the instant they expire at where they do, asked before each
  signature. Long-lived `Credentials` are a provider of themselves.
  `Kept` holds what a provider answered until `MARGIN`, five minutes,
  before it expires, and answers it on past a failed ask until it does.
- The providers read the keys the variables hold (`Environment`), ask the
  endpoint of an ECS task or an EKS pod (`Container`), or ask STS's
  `AssumeRoleWithWebIdentity` with the token of a web identity
  (`WebIdentity`), each through any `Http`. `Configured` is the one the
  variables name, chosen as the SDKs choose. A `CredentialsError` is its
  `kind()`, a word such as `unset` or `refused`, a `CredentialsKind` from
  `reason()`, and a sentence with no credential in it.
- A container's endpoint is held to its address, and is asked over plain
  HTTP of that address or this machine alone, as its token travels in the
  clear. Each request is made and each answer read by a pure function,
  and the body an answer came in is wiped once it is read.
- A region is written as AWS writes one, a label of a host name in lower
  case from a letter (`is_region`), since it stands in a host and is
  compared as written in a signature's scope; a signer, a preview and a
  region's endpoint refuse another name (`bad_name`), and a caller checks
  a setting with it when it reads one.
- `Endpoint`: a service's URL in its region's partition, or at a URL the
  caller names. `configured` reads the variables the SDKs read for one,
  and `configured_region` the region, `AWS_REGION` and then
  `AWS_DEFAULT_REGION`, an empty one naming none.
- `secrets`: Secrets Manager's `GetSecretValue` as a request value, a
  `POST` of its JSON API that may be sent again, signed as any other; and
  its answer read within `MOST_ANSWER_BYTES` into a `SecretValue`, whose
  text or bytes are each a `Secret` and whose body is wiped once read.
  `values()` reads the text as the console writes it, one JSON object of
  names and their values, into a `Secret` named by each name: a string as
  its text, a number, `true` and `false` as their JSON text, and `null`,
  an array or an object refused by the member's name, never its value. A
  member named twice is refused, as one reader takes the first and another
  the last. A refusal is told by its status and its error's type, and what
  Secrets Manager said is quoted withheld, cut to `MOST_SAID` characters.
- `s3`: an object of S3's, or of a service that speaks its API, as a
  request value: a `Bucket` reached by its path at an `Endpoint`, its
  name held to S3's rules, and a key of at most `MOST_KEY_BYTES` with no
  `.` or `..` segment, which a client would resolve, written a segment at
  a time, each byte that is not unreserved escaped. `get` reads at most
  its bound of the object, and at least `MOST_REFUSAL_BYTES`, so a
  refusal is read whatever the bound; `head` asks whether a key holds an
  object; `put` writes one whole, its body sealed, and `delete` takes it
  away, both sent again where they went unanswered. `object` reads the
  answer within the bound, a `404` that names no code but `NoSuchKey`
  being a key that is not there and `NoSuchBucket` a refusal; `found`
  and `done` read the others. A refusal is told by its status and the
  code its error document names, and what its `Message` says is quoted
  withheld, cut to `MOST_SAID` characters; nothing of a body that is no
  such document is, as a proxy's page may echo the key. Each is signed
  under `Rules::S3`.
- `Bucket::list` asks `ListObjectsV2` for the keys that begin with a
  prefix and sort after a key, at most `MOST_KEYS` an answer, each name
  URL-encoded, and below one `/` alone where it is not deep. `listed`
  reads the answer of at most `MOST_LISTING_BYTES`: its keys, its common
  prefixes and the key to ask on after. An answer that is no such
  document, read whole, is `S3Kind::Listing`.
- An object is put in parts, S3's multipart upload, where it is too large to
  be held whole: `Bucket::begin`, `put_part`, `join` and `let_go`, and
  `uploads` for those nobody finished. `joined` reads a `200` whose body says
  the join failed as the refusal it is, and `let_gone` one S3 does not know as
  gone.
- It is read in pieces the same way. `stored` reads a `HEAD` for its length and
  its strong entity tag, and `Bucket::get_piece` asks for a range `If-Match`
  that tag. `piece` answers those bytes, or `S3Kind::Changed` where another
  object is at the key, whether S3 says so by a `412` or by another tag.
- `Bucket::upload` is one object a browser may put by S3's POST Object: its
  key, its media type, the most bytes it holds and, where one is given, the
  SHA-256 of them. `Upload::form` signs it as a `PostForm`: a URL and the
  fields before the file, every one of them a condition of its policy.
- `Bucket::put_as` is a `PUT` to presign, which signs the key, the media
  type and the time. A form is what bounds a size, as that signs none. It
  is S3's own: R2 does not take one. The bytes are held to the size and the
  checksum and to nothing else, so the media type says what the object is
  kept as and not what it is.
- A key that holds `${` is refused, as S3 fills in the file's name there.
  `Signer::policy` signs a policy a caller wrote, and AWS's published one is
  a vector.
- `lambda`: the HTTP payload 2.0 a function URL or an API Gateway HTTP API
  hands a function, read into a `RequestPayload` within `Limits` (6 MiB,
  the most Lambda hands a function it waits for, and 128 deep), its
  `cookies` joined by a `;` and a space into a `cookie` header again, its
  body read from base64 where it came in it, and written back as an event,
  each `cookie` pair in `cookies`. `lambda::response` writes an `http::Response` as the
  payload a function answers with, each `Set-Cookie` in `cookies`, every
  other header once in lower case with its values joined by `,`, and a
  body that is not UTF-8 in base64. What is written is a `SecretText`
  whose header values, cookies, path, query and body are its secrets. An
  event that is no HTTP request of payload 2.0, such as a scheduled one,
  is told apart by its kind, `not_http`.
- Nothing reads a clock, the environment or the network: the caller hands
  over the time, the variables, the secrets and the client.
- What each error says is a message of the crate's catalog, and `said()`
  its id with its arguments: a refusal is the service's opening with its
  status, then its code and its words, both private, and a member's name
  is private too.
- Vectors: the test suite AWS publishes for the signature, the requests
  and answers Secrets Manager's, Lambda's, STS's and the container
  endpoints' documentation give, and cases written here for the rest. `store-dynamodb` signs with it, and
  `files-s3` reaches a bucket through `s3`.
- `aws-lambda`, a backend of `aws`: a function run under Lambda's runtime
  API (`2018-06-01`), the conversation a custom runtime has with Lambda
  over HTTP on its own machine. Every request of it, and how each answer is
  read, is a value that does no I/O, sent through any `Http` the program
  hands over, so the loop is the same on any client and runs on no runtime
  of its own. `Runtime::from_vars` reads where the API is from
  `AWS_LAMBDA_RUNTIME_API`, refusing anything but a host and a port;
  `Runtime::invoked` reads the answer to the request for the next
  invocation into what comes `Next`: an `Invocation`, its event read
  within 6 MiB and its `Context` (the request's id, which a path carries
  only where it is made of unreserved characters and is no dot segment,
  its deadline, the function's ARN and the trace header); a failure to
  answer it with, where its deadline or its event cannot be read; a wait
  that timed out, asked again, as Lambda asks a runtime to set no timeout
  on it; or a reason to stop, where the API cannot be reached, answers
  with anything but a success, or hands over an invocation with no id.
  `Given::of` reads what the API said to an answer: taken, refused (`4xx`,
  after which the invocation is failed with `Runtime.RefusedAnswer`), lost,
  or a `5xx`, on which Lambda asks a runtime to exit. A `Failure` is
  written as `{"errorMessage", "errorType"}`, its type in
  `Lambda-Runtime-Function-Error-Type` too where a header can carry it,
  and an answer that holds a secret is sent sealed. `run` loops `step` until
  the runtime stops, and `unstarted` reports a function that could not
  start. `Function` is the port a function implements; `Served` serves each
  HTTP request of payload 2.0 with a `Serve`r, reading it with
  `aws::lambda` and writing its response back, and hands every other event
  to a function of its own, which by default fails it as
  `Runtime.UnhandledEvent`. Nothing streams a response, and the extensions
  API is not here.
- What a `RuntimeError` and a `RunError` say is a message of the crate's
  catalog. A `Failure` is an answer to whoever invoked the function, in the
  words it was given.
- Vectors (`vectors/aws-lambda/`): where the API is, each answer to the
  request for an invocation, the requests that answer and fail one, what
  the API says to them, and what `Served` answers an event with.

## L2 `lunarlight-oci` (Rust only)

- A password bound to hosts is sent to those alone, and a token issued
  for it is bound as it is. A token service on another host than the
  registry is asked with the password, so its host is one the password
  is bound to.
- The OCI Distribution API as requests and answers. A `Flow` asks for
  each request it needs sent and reads each answer, so it runs over any
  `Http` (`run`), in any runtime and against a recording.
- An image reference read as Docker reads one, Docker Hub's defaults
  filled in, a repository's name held to the grammar by
  `repository_written`, upper case refused as every registry refuses it,
  and a tag to `version`'s `MOST_TAG_BYTES`; a registry at its origin
  (`Registry::at`) or under a path of it (`Registry::under`), its pages,
  uploads and redirects held to its origin; tags, and the repositories of the registry's catalog, each
  listed page by page, by `Link` or, where the registry is paged by
  `PageBy::Last`, by the last entry alone, a `Link` saying only that
  there is more, or the first page alone with a given `n` (`first_page`),
  as a `Listing` with its first page's `Date`; manifests, as `Fetched`
  with the answer's `Date`, and indexes of OCI and of Docker's second
  schema read by their body's media type first and resolved to a
  `Platform` by containerd's names; blobs fetched, asked
  after with a `HEAD` (`exists`), pushed, and mounted from another
  repository of the registry, or uploaded where the registry begins an
  upload instead, as `Pushed` says; an artifact's manifest pushed under a
  tag.
- A refusal says how long the registry asks to be left alone
  (`Error::retry_after`): by its `Retry-After`, or by the reset of its rate
  limit where that was reached.
- A listing ends only where the registry says it does. The distribution
  specification lets a page hold fewer entries than were asked for only
  where there are no more or where it carries a `Link`. So under
  `PageBy::Last` a short page whose `Link` cannot be read is not the
  last: the page after its last entry is asked for, which needs nothing
  of the `Link`, and a listing that has ended answers it with no entry.
- A page with no entry is followed where its `Link` leads, unless to
  itself, through at most 100 such pages. Under `PageBy::Last` it leaves
  nothing to ask after, so it ends the listing, and `Listing::more` says
  whether its `Link` may name a next page.
- A catalog passes over a name that is not written as a repository's,
  since one registry holds the repositories of many.
  `Listing::passed_over` counts every one and keeps the first
  `MOST_PASSED_OVER` (100) names, each cut to `MOST_NAME` (255) bytes.
  Such a name is listed once at most, counts to `Limits::repositories`,
  and is what the page after it is asked for by. A tag that is not one is
  refused.
- What refers to a manifest (`Session::referrers`), as `Descriptor`s:
  the referrers API's index, paged by its `Link` alone; where the
  registry answers that API with `404`, the index the referrers tag
  schema keeps under `<algorithm>-<encoded>`, the encoded part cut to 64
  characters; and beside either, for a SHA-256 subject, the manifest
  cosign keeps under `sha256-<hex>.sig`, read as the referrer cosign
  writes where it keeps one, of the artifact type `COSIGN_SIGNATURE`, and
  found once where a listing names it too. A listing of no index, a
  referrer listed twice and more than `Limits::referrers` are refused. A
  caller that asks for one artifact type has the registry asked to
  filter, and filters what it answers again; cosign's tag is asked only
  for its own type. One listed without a type is then read for it, its
  manifest's `artifactType` or its config's media type, `MOST_UNTYPED` (64)
  at most; a list with more is refused. Nothing is fetched but those.
- The signatures kept beside an image (`Session::signatures`), fetched as
  `Signed`: the layers of its referrers of a Sigstore bundle's type,
  cosign's and in-toto's, and of the manifests under `sha256-<hex>.sig`
  and `sha256-<hex>.att`, each told by its `SignedForm`. A referrer listed
  without a type, or under the media type of an image's or the empty config,
  is read and told by what its manifest says. At most
  `MOST_SIGNATURES` (64), of `MOST_SIGNATURES_BYTES` (64 MiB) together,
  are fetched, and as many manifests read, and more are refused.
  `lunarlight-sigstore` judges them.
  Whoever may push to the repository can cause that refusal, by adding
  signatures until there are too many. The image is then not verified, and
  the crate's README says what an operator does.
- The `Content-Type` a manifest is answered with is read strictly by
  default, and leniently where the caller chooses that reading
  (`Registry::media`) for registries that write it otherwise. A
  manifest's own `mediaType` is always read strictly. An index's entries
  are read strictly by default, and leniently where the caller chooses
  (`Registry::entries`): a manifest without `schemaVersion` is read, and
  an entry without its media type or length, or with a digest of an
  algorithm that cannot be checked, is passed over, unless it is the
  entry the index is resolved to, which is refused as a strict reading
  refuses it.
- A registry's `Bearer` or `Basic` challenge is answered once per
  session, as `http` reads it. A token is asked for only at the
  registry's own origin or at one it was given, never at a realm with a
  login in it, with no `Accept`; again where the registry refuses it, and,
  where the registry has a `Clock`, `TOKEN_MARGIN` (10 s) before the end
  its token service gave it, a minute (`TOKEN_LASTS`) where the service
  names none. `Answering` chooses a token of the challenge's scope alone,
  and a `401` without a challenge this answers, or a `403` to a token,
  handed back as the registry's answer.
- A token is a secret named after the password it was issued for, or
  "the registry's token", and a URL the registry led to is named too, so
  a caller that refuses a secret with no name can send them. What a token
  service answered carries its origin, so an error says which party
  refused, and a `Basic` challenge where no credentials were given is
  `NoCredentials`, told apart from a refusal.
- A digest is computed over the bytes that arrived, never taken from the
  registry's word, and content asked for by its digest is refused where
  its bytes have another. A blob is followed to the registry's own
  origin with its credential and to the origins it was given without one
  (Docker Hub's are Cloudflare's and CloudFront's), by `egress`'s
  `Egress::following` or by the flow where the client hands the redirect
  back, at most five times, and is refused as `Redirected` anywhere else.
  `Registry::of` knows the storage of Docker Hub, GitHub, Quay, Microsoft
  and Amazon's public registry, each from its vendor's documentation. A
  host below a domain is let through only where the whole domain is the
  registry's (`redirecting_below`, `*.data.mcr.microsoft.com`).
- Credentials HTTP Basic cannot carry (a username with a `:`, a control
  character in either) are refused when they are given, so no request of
  a registry given credentials goes out without them.
- What a refusal says is a message of the crate's catalog, the client's
  account of the answer around it and the origin it led to private in it.
  `said()` is its id with its arguments.
- A token, a password and a URL a registry signs are secrets. Reads are
  bounded by `Limits`, a page by `Limits::page_bytes`, and a manifest's
  4 MiB bound is raised past the specification's only where the caller
  lifts the cap (`Limits::manifest_cap_lifted`), to the number it sets.
  A manifest, a token service's answer and a page are read 128 deep at
  most, and one in which an object names a key twice, an annotation
  among them, is malformed: two readers of one digest would each be told
  another. Vectors under `vectors/oci/`, and its flows are
  replayed from cassettes in the order they were recorded.

## L2 `lunarlight-sigstore` (Rust only)

- Sigstore's keyless signatures verified, sans I/O and with the clock
  handed in, in the order of the client specification's section 4. Signing
  is not here.
- A `Bundle` of version 0.1, 0.2 or 0.3 (`Bundle::from_json`), and what
  cosign keeps in a layer's annotations (`from_cosign_signature`,
  `from_cosign_attestation`). A key in place of a certificate is refused.
- The identity is not optional: a `Check` takes an `Expected`, an issuer
  and a subject, each a `Rule`, `exactly` or `like` a glob in which no `*`
  takes a `/`. A pattern that spells nothing is refused. `claiming` holds
  what else Fulcio wrote.
- The `TrustedRoot` is handed in as JSON. TUF is not read here: a client of
  it, `tuf`, keeps state between runs to notice a rollback, and has a
  network. Each
  key and authority counts only for the period the root gives it. A root
  that names two logs of a kind by one id is refused, as their order would
  say whose word is taken.
- An entry of Rekor v1 is held to its signed entry timestamp, and any
  entry to its proof (RFC 6962) up to a checkpoint the log signed (C2SP's
  signed note). A promise without a proof is taken only of version 0.1 and
  of cosign's annotations.
- A Rekor v2 log signs no entry timestamp, so a timestamp authority says
  when (RFC 3161): one signer, a certificate for timestamps alone, and a
  chain that held at that moment. Where the root lists the certificate the
  authority stamps with, no other of its issuer's is taken, nor one that is
  not the certificate the token signs the digest of, where it signs one (RFC
  2634, RFC 5035). At least one time must be known, and none may be later
  than now.
- At every time known, the certificate's chain, its authority and the log's
  key must have held. A certificate transparency log must have signed for
  the certificate (RFC 6962, section 3.2).
- The entry must be of this signature, certificate and content:
  `hashedrekord` 0.0.1 and 0.0.2, `dsse` 0.0.1 and `intoto` 0.0.2.
  Another kind is refused, cosign's old `intoto` 0.0.1 among them.
- A private instance is checked `without_a_log` and
  `without_certificate_transparency`, each said by name. An entry that is
  there is checked all the same.
- Everything read counts by default. A caller takes less by name:
  `Check::timed_by` (`TimeSource`), `entered_as` (`EntryKind`) and
  `written_as` (`BundleVersion`, cosign's annotations among them).
- A source of time that does not count is not asked: an authority's
  timestamp is passed over unread, and an entry is proved to be in its log
  with its moment left out. Where the log alone counts, every entry carries
  its signed entry timestamp, or the bundle is refused as `no_time`.
- An `Identity` says which kind of name its subject is (`SubjectKind`): an
  address, a URI or a username.
- A refused issuer, subject or claim gives the identity found,
  `Error::identity`, and only where the signature holds in all else: a
  certificate is public, and proves nothing beside another's signature.
- `Check::message` is over bytes, `Check::statement` over a DSSE envelope
  whose in-toto subjects hold the `Artifact`, and `Check::image` over
  cosign's simple signing. `Statement::provenance` reads SLSA 0.2 and 1.
- Bounds: `MOST_BUNDLE_BYTES` (16 MiB), `MOST_ROOT_BYTES` (1 MiB),
  `MOST_WITNESSES` (16 entries, and 16 timestamps), `MOST_PROOF_HASHES`
  (64), `MOST_CHECKPOINT_BYTES` (16 KiB), `MOST_TRUSTED` (64) and
  `MOST_TOKEN_CERTIFICATES` (16). JSON that names a key twice is refused.
- Vectors under `vectors/sigstore/`, of an instance made for them, and
  published bundles under the crate's `tests/fixtures/`.
- What each refusal says is a message of the crate's catalog, with the
  chain's or the verifier's own as an argument, and `said()` its id with its
  arguments.

## L2 `lunarlight-registry` (Rust only)

- Package registries as requests and answers: the newest versions of a
  package on npm, crates.io, Packagist, a Python index and Docker Hub, and
  the packages of an npm scope, a Packagist vendor, a crates.io owner or a
  Docker Hub namespace. Each is an `http::Flow`, sent through any `Http`
  by `run` or answered by hand, so it runs in any runtime and against a
  recording.
- `Api` is a registry at its public instance or at a mirror's base, with
  the credential each registry takes its own way: npm's token as a bearer
  token, Private Packagist's as HTTP Basic with the user `token`, a
  private Python index's as HTTP Basic with its account, and a Docker Hub
  personal access token exchanged with its username, in a sealed body,
  for Docker Hub's own token before the first request. A token sent as
  HTTP Basic that holds a control character is refused when it is given
  (`bad_token`); Docker Hub's, sent in JSON for the exchange, is taken.
  crates.io takes
  none, and no request to it is written until the caller says who asks
  (`Api::identified`), as its crawler policy requires.
- A version is read into a `Release` with when it was published, where
  the registry says, and its version read in the registry's scheme by
  `version`: Semantic Versioning's for npm and crates.io, Composer's for
  Packagist, PEP 440's for a Python index and a tag's for Docker Hub.
  `Releases` lists them the most recently published first, and its
  `highest` is the highest by the scheme's order, a version the scheme
  gives no order passed over.
- Packagist's minified metadata (`composer/2.0`) is expanded as Composer
  expands it, a key left out taken from the entry before and one given as
  `__unset` gone, for the version and its time alone, so no answer is
  copied once for each version; its development branches are read apart,
  at `~dev`. A Python index's page is asked for as PEP 691's JSON first
  and PEP 503's HTML after, read as the media type it answers with, and
  refused at another major version of the Simple API (PEP 629). One
  answered as `application/json`, which PEP 691 declines as an alias, is
  read only where its body is a page of the first major version, of the
  project asked for.
- crates.io's and Docker Hub's versions are read a page at a time: the
  first page alone, or back to a moment (`Versions::since`) within
  `Limits::most_pages`. A page reaches back as far as the time its
  listing is ordered by says: `created_at` on crates.io, a yanked version
  among them, and `last_updated` on Docker Hub, never the push before it.
  Docker Hub's tags are listed by name where `Versions::tags_by` says, and
  then reach back to no moment.
- `conditional` makes a `Conditional` flow of either, asked with the
  validators of what the caller holds. It alone finds `Unchanged`, as a
  `Revisited`; a `304` to a request that carried none is refused as
  `Answered`.
- A listing whose last page was read is `whole` only where the registry
  counts no more than its pages listed: Docker Hub's `count` and crates.io's
  `meta.total`.
- A next page is followed only below the API it was asked of. One
  anywhere else is sent no request: it ends the listing, which is handed
  over as far as it was read, `whole` false, with `Elsewhere` and its
  origin. `Api::pages_by_number` asks a mirror of Docker Hub for each page
  by its number, below the mirror's own base, whatever URL it hands on.
- A Packagist vendor is listed by packagist.org's `list.json` for
  `Api::public`, and by the Composer repository's own `packages.json` for
  an API at a base; `Api::vendors_listed_at` names the base and the
  `VendorListing` instead. The credential goes there only where it is
  below the API's base.
- `Packages::counted` is how many repositories Docker Hub counts in a
  namespace, or crates of an owner's crates.io does, and `Namespace::first_page` reads no further, as Docker Hub
  refuses the pages past the first hundred without an account. A listing
  that names a package outside the namespace is refused as `Outside`, and
  `Error::named` is that name, what reads as a credential withheld.
- An answer is read within each registry's own bytes, 32 MiB of an npm
  packument or a Python project's page, 16 MiB of Packagist's metadata
  and 4 MiB of a page, and its versions and packages within `Limits`.
  Every JSON answer is read through `json`'s strict reader. A credential
  is a secret, and a refusal keeps what the registry said with anything
  that reads as a credential withheld. Vectors under `vectors/registry/`.
- What a refusal says is a message of the crate's catalog, the client's
  account of the answer around it, and the registry's words and the name its
  listing gave private in it. `said()` is its id with its arguments.
- `lunarlight-ask`, a tool, asks this engine, `oci`, `version` and `forge`
  what a script needs of them: 21 questions, each two names and its words.
  It reads and never writes. It is one command and no package of each
  language, as a script in any starts it, and a crate of its own beside
  `check`, whose archive is built for one system and which asks no service.
- Its answer is one JSON object on the standard output. Where there is
  none, that is empty, and a problem document is on the standard error, with
  the engine's `kind`, the status `answered`, what was `said` and
  `retry_after`. Ten codes, `ASK_FAILED` to `ASK_UNREADABLE`, exit with 1
  to 10, each its own.
- Every sentence of a problem the command writes itself is a message of
  the crate's catalog, with its id and its arguments; an engine's problem
  says its own.
- A listing is read to its end or says `whole` false. One in no order of
  age, an image's tags among them, is refused past what is read and never
  cut, as nobody could tell what is missing.
- A credential comes from a variable `--token-env` names or from the
  standard input, and no variable is read unnamed. It is withheld by its
  value from every text of the answer, every annotation's name and what is
  said of a problem, and no refusal quotes an argument. One of fewer than 8
  bytes, which stands in an answer by chance, is refused.
- What it writes is `ci`'s `inert_json`: no character of a service's acts
  on a terminal or a CI's log.
- Its client is `egress-reqwest`'s, held to the public internet over HTTPS,
  five redirects and one time for the whole question, 60 seconds or up to
  600. `--inside` names hosts of the caller's own: requests then lead to
  those, inside or not and over plain HTTP too, and to no other host.
