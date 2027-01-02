# ext-lunarlight

The engines of Lunarlight as one PHP extension, built from Rust with
[ext-php-rs](https://github.com/davidcole1340/ext-php-rs). PHP loads it as
`lunarlight`, and no Composer package of this repository is loaded
beside it (SPEC 2.3).

Every component is glue over its crate (ADR-0017). Each class turns PHP's
values into the crate's types, calls the crate's typed API, and turns what
it answers into PHP's values, with no JSON between them.
`lunarlight-bridge` is for the hosts that cannot call a crate; the
extension, in PHP's own process, can.

Where an engine asks something only PHP can answer, the extension calls
the callable or the object it was handed as the crate calls its port: an
application's functions as a message is written, the client a recorder
sends a request through, the store a delivery is accepted once by, or a
clock.

## What it carries

Each component is a Cargo feature of its own name, every one by default.
Each layer is one that turns on the components of that layer it carries:

- `base` is `secret`, `clock`, `cbor`, `named`, `shown`, `backoff`,
  `glob`, `ip` and `units`;
- `values` is `cloudevents`, `codegen`, `crypto`, `csv`, `http`, `ident`,
  `json`, `locale`, `merge`, `problem`, `schedule`, `socket`, `sse`,
  `toml`, `trace` and `yaml`;
- `engines` is `redact`, `openid`, `webhook`, `statement`, `messageformat`,
  `crawl`, `jsonld`, `prose`, `codeowners`, `ical`, `config`, `ci`,
  `token`, `webpush`, `activitypub`, `gateway`, `mail` and `oauth`;
  `webhook` turns on `openid`, whose `IdToken` the Bot Framework's token
  is;
- `edges` is `egress`;
- `proof` is `cassette` and `doctor`.

`egress` turns on `socket`, whose dials it judges.

`crypto-rustcrypto`, an adapter and in no layer's feature, is `crypto` and
its PKCS#12 bundles. `egress-tokio`, an adapter too, is `egress`
and a WebSocket opened through the policy. The extension registers each component's version as
`LUNARLIGHT_<COMPONENT>_VERSION`.

Every class, and every interface an application implements, is under
`Lunarlight\<Component>\`. They are the extension's own: no package is
loaded beside it.

A plain value an object holds is a read-only property, written `$name`
below, which a getter of the extension serves; what may hold a credential
is behind a method.

| Component | Classes |
|-----------|---------|
| `secret` | `Secret` (`$name`), `SecretText`, `Withholder` (`$marker`), the interface `HoldsSecret`, and for a secret bound to hosts `Bound` (`$hosts`, `$takesPlain`), `Carried` (`$name`), `Misdirected` (`$reason`, `$secret`, `$host`) and `BoundError` (`$place`, `$reason`, `$at`) |
| `clock` | `SystemClock`, `StoppedClock`, the interface `Clock` |
| `cbor` | `Document`, `Item`, `Entries`, `Integer`, `Limits`, `CborError` (`$reason`, `$at`), the enums `Reason` and `Shape` |
| `named` | `Budget`, `Nearest`, the enum `Casing`, whose cases have a method |
| `shown` | `Shown` |
| `prose` | `Prose`, of static members alone |
| `backoff` | `Backoff` (`$first`, `$longest`, `$jitter`), `Jitter` (`$percent`), `Draw`, `Target` (`$hash`), `Trip` (`$failures`, `$pause`, `$trial`), `Admission` (`$kind`, `$until`, `$admitted`, `$breaker`), `Outcome` (`$kind`, `$target`, `$after`), `Breaker` (`$failures`, `$trips`, `$openUntil`, `$trialUntil`, `$target`), `UnreadableBreaker`, `Rate` (`$every`, `$burst`), `Taken` (`$admitted`, `$remaining`, `$wait`, `$fullIn`, `$bucket`), `Bucket` (`$fullAt`), `UnreadableBucket`, the enums `AdmissionKind` and `OutcomeKind` |
| `glob` | `Glob`, `Options`, `Limits`, `Captures`, `Capture` (`$wildcard`, `$name`, `$text`, `$start`, `$end`), `Candidate` (`$name`, `$text`, `$start`, `$end`, `$after`), `GlobError` (`$reason`, `$length`, `$most`, `$at`), the enums `Wildcard` and `Reason` |
| `ip` | `Address`, `Carried` (`$form`, `$ipv4`, `$server`), `Special` (`$range`, `$name`, `$source`, `$destination`, `$forwardable`, `$globallyReachable`, `$reservedByProtocol`), `Range`, `IpError` (`$reason`), the enums `Form` and `Reason` |
| `ident` | `Gtin` (`$text`), `Iban` (`$text`, `$country`, `$bban`), `Kvk` (`$text`), `Postcode` (`$text`, `$digits`, `$letters`), `Vat` (`$text`, `$country`, `$number`), `Dialling` (`$code`, `$trunk`, `$exit`), `Phone` (`$text`, `$digits`), each read by a static method and none of which a printer shows, `Reading` and `Sums`, of static members alone, `IdentError` (`$scheme`, `$reason`), which holds nothing of the text and implements `Problem\Explain` where the build carries `problem`, the enums `Restricted`, `Country`, `Scheme` and `Reason`, whose cases have methods |
| `http` | `Headers`, each value a `SecretText`, a text held as a received one is, `HeaderError` (`$reason`, `$at`, `$secret`), `ShownHeaders` (`$names`), the headers of a received message whose values a dump shows, `ShownHeadersError` (`$reason`), `HostName` (`$name`, `$folded`, `$rooted`, `$labels`, `$specialUse`, `$customary`), `HostNameError` (`$reason`, `$at`), `HttpDate`, `Authorization` (`$scheme`) and `Credential`, which show their scheme or their redaction alone and hand a credential over as a `Secret` or a `SecretText`, `CredentialError` (`$reason`, `$at`), `Percent`, `PercentError` (`$reason`, `$at`), `MediaType` (`$essence`, `$type`, `$subtype`, `$suffix`, `$parameters`, `$written`), `Structured`, `Item` (`$bare`, `$parameters`), `InnerList` (`$items`, `$parameters`), `Bare` (`$kind`), which shows its kind alone, `StructuredError` (`$reason`, `$at`), `Link` and `WrittenLink` (`$relations`), each target a `SecretText`, `LinkError` (`$reason`), `Reference`, `Target`, which hands its target over as a `SecretText` and its query and each parameter's value as a `Secret`, and shows its path without a key in it, `TargetError` (`$reason`, `$at`), `Base` (`$origin`), which shows its URL without its credentials, `BaseError` and `AuthorityError` (`$reason`), `IdempotencyKey` (`$key`), `IdempotencyKeyError` (`$reason`, `$at`), `FormLimits` (`$mostBytes`, `$mostFields`), `Form` (`$repeated`), which shows its names alone and hands each value over as a `Secret`, `FormError` (`$reason`), `MultipartLimits` (`$mostBytes`, `$mostParts`, `$mostHeaderBytes`, `$mostPartBytes`, `$mostNameBytes`), `Boundary` (`$text`), `Multipart` (`$repeated`), which shows its parts' names alone, `FormPart` (`$name`, `$fileName`, `$safeName`, `$contentType`, `$at`), which hands its content over as a `Secret`, `MultipartError` (`$reason`, `$at`, `$part`), `PathTemplate` (`$template`, `$parameters`, `$rest`), `TemplateError` (`$reason`), `FillError` (`$reason`, `$parameter`), `ByteRange` (`$first`, `$last`, `$suffix`, `$written`), `ByteRanges` (`$ranges`, `$written`), `Part` (`$first`, `$last`, `$length`), `ContentRange` (`$part`, `$complete`, `$written`) and `RangeAnswer` (`$status`, `$contentRange`), each position its decimal digits, `ContentCoding`, `ByteRangeError` (`$reason`, `$at`), `Proxy`, `Client` (`$address`, `$proto`, `$host`), `Listening` (`$port`), `NotHere` (`$reason`), `SetCookie` (`$name`, `$expiresAt`, `$maxAgeSeconds`, `$domainNamed`, `$pathNamed`, `$sameSiteNamed`), which shows its value's redaction alone, `Cookies`, `CookieError` (`$reason`), `Jar` (`$keptBy`), which shows how it keeps cookies and none of them, `JarError` (`$reason`), `Request` (`$method`, `$most`, `$sealed`, `$repeatable`), which hands its URL over as a `SecretText` and its body as a `Secret`, `Response` (`$status`, `$most`), which hands its body over as a `Secret`, each showing its header names and its body's length alone, `HttpError` (`$unanswered`, `$url`, `$reason`, `$attempts`, `$connected`), each without its credentials, `CallError` (`$reason`, `$status`, `$said`, `$most`), `NextPage` (`$untaken`, `$origin`), `NextPageError` (`$reason`, `$origin`), `PartError` (`$reason`), `Validators` (`$etag`, `$lastModified`), whose `unchanged()` reads a `304`, `Stamped` (`$at`), `Cursor` (`$validators`, `$mark`) and `ReadBack` (`$pages`, `$changed`, `$cut`, `$newest`), which show no id, `Step`, `Session`, which runs a `Flow` through a callable that sends each request and shows no token, `SessionError` (`$reason`, `$status`), `Csp`, `CspSource` and `Nonce`, which shows its redaction alone, `SecurityHeaders`, which refuses a name its header's grammar does not hold by a `ValueError`, `Quota`, `Retirement`, `RetirementError` (`$reason`), `CacheDirective`, `CacheControl`, `CacheControlError` (`$reason`), `EntityTag` (`$weak`, `$written`), `Revision` and `Conditions`; each refusal implements `Problem\Explain` where the build carries `problem`. The interface `Flow`, the enums of each refusal's kinds, and `MediaReading`, `Plain`, `Method`, `Forwarding`, `SameSite`, `Scope`, `QueryReading`, `UnansweredKind`, `UnconnectedKind`, `Untaken`, `After`, `CspDirective`, `SecurityPart`, `Referrer`, `OpenerPolicy`, `ResourcePolicy` and `Weighed` |
| `units` | `Size`, `Places` (`$count`), `Written` (`$unit`, `$places`, `$whole`, `$fraction`), `UnitsError` (`$reason`, `$meant`), `Duration`, `Rate` (`$count`, `$per`), `TimeError` (`$reason`, `$meant`), the enums `System`, `Unit`, `Bare`, `Reason`, `TimeUnit` and `TimeReason` |
| `redact` | `TooMany`, `InvalidRule` (`$reason`), `Leak`, `Checked` (`$text`), `Keys`, `Shape` (`$name`), `Rules`, which a `Redactor` and a `Learned` are made of and which show their marker and how many values they hold and none of them, `Redactor`, which shows its marker alone, `Stream` (`$report`), `Report`, `Gate`, which looks for a `Secret` or a text and shows how many it was handed, `Alike`, `Difference` (`$pointers`, `$pointer`), which says where two values differ and never what, a key that would be redacted withheld, `Learned`, which holds each value learned while the process runs until it can no longer be valid, told the time by PHP's clock or the one it is given, its `Clock` or PSR-20's, unless it is held `forGood()`, hands out a `Redactor` and a `Gate` of them, and shows none of them, `Spelling`, `Reference`, which says whether a name is one a redactor leaves as a reference, the enum `Checksum` |
| `openid` | `Rules`, which shows the redaction of what it holds, `Screened` (`$issuer`, `$keyId`), `IdToken` (`$issuer`, `$id`, `$until`), which shows its issuer alone, `Refused` (`$reason`, `$what`, `$timing`), which implements `Problem\Explain` where the build carries `problem`, the enums `Timing` and `Reason` |
| `webhook` | `Key` (`$id`), `Sent` (`$method`), `Verifier`, `OpenId` and `Jwks`, each of which shows the redaction of what it holds, `Scheme` (`$name`), `Verified` (`$scheme`, `$proof`, `$id`, `$until`), whose `ofToken()` makes an `OpenId\IdToken` a delivery that was presented, `BotFramework` (`$appId`, `$cloud`), `Endorsement` (`$endorsed`, `$passedOver`), `Refused` (`$reason`, `$what`, `$timing`), and with `webhook-sign`, `PrivateKey` (`$id`) and `Signer`, which show their key's redaction, and `Unsigned` (`$reason`), the interface `Seen`, the enums `Vendor`, `Hash`, `Encoding`, `Proof`, `Timing`, `Reason` and `UnsignedReason` |
| `json` | `Json`, `Document` (`$duplicates`), `Itemised`, `Node` (`$kind`, `$span`, `$shadowed`), `Key` (`$span`), `JsonNumber`, `JsonObject`, `Pointer`, `Limits`, `Layout` (`$indent`, `$lineEnd`), `NewValue`, `Edits`, `Replacement` (`$range`), `Session`, `JsonError` (`$reason`, `$at`, `$textLine`, `$limit`), `PointerError` (`$reason`, `$at`), each of which implements `Problem\Explain` where the build carries `problem`, `RpcCall`, `RpcFailure` (`$code`), `RpcReply`, `Rpc`, `RpcBatched` (`$isBatch`), `RpcRequest` (`$version`, `$method`, `$notification`), `RpcAnswer` (`$version`), `RpcFault`, `RpcInvalid` (`$reason`, `$at`, `$version`), which implements `Problem\Explain` too, the enums `Reason`, `PointerKind`, `LineEnd`, `Integers`, `RpcVersion` and `RpcFlaw` |
| `csv` | `Limits`, `Reading`, `Table` (`$delimiter`, `$encoding`, `$marked`), `Row` (`$line`), `Writer`, `Guard`, `CsvError` (`$reason`, `$fileLine`, `$at`, `$most`), which implements `Problem\Explain` where the build carries `problem`, the enums `Delimiter` and `Reason` |
| `merge` | `Keyed`, of static members alone, `Merged` (`$clean`), `Conflict` (`$kind`, `$deleted`), `TextMerge` (`$clean`), `Hunk` (`$clean`), each of which keeps a map's keys and values or a text's lines behind methods, `Limits`, `MergeError` (`$reason`, `$version`, `$most`), which holds nothing of a text and implements `Problem\Explain` where the build carries `problem`, the enums `Kind`, `Side`, `Version` and `Reason` |
| `cloudevents` | `Event` (`$id`, `$type`), whose source, subject and extensions are behind methods, `Data` (`$kind`, `$length`), `Limits`, `Message`, whose headers are `Http\Headers`, `Received` (`$mode`), `CloudEventError` (`$reason`, `$attribute`, `$event`), which implements `Problem\Explain` where the build carries `problem`, the enums `Reason`, `Mode` and `DataKind` |
| `cassette` | `Cassette` (`$recordedAt`), `Exchange` (`$request`, `$response`, `$failure`, `$unconnected`, `$latency`), `Asked` (`$method`, `$body`), `Answered` (`$status`, `$body`) and `Body` (`$length`, `$scrubbed`, `$omitted`), whose URL, headers and bytes are behind methods, `Scrub`, which shows how many secrets it is told of, `Matching` (`$paths`, `$query`, `$headers`), `Replay` and `Recorder`, which take an `Http\Request` and answer an `Http\Response`, `ReadError` (`$reason`, `$meant`), `Refused` (`$reason`, `$places`), `Strayed` (`$unmatched`, `$unused`), `Unused` (`$place`, `$request`) |
| `doctor` | `Check` (`$id`, `$title`, `$status`, `$what`, `$means`, `$todo`, `$location`), `Location` (`$file`, `$line`, `$column`), `Evidence` (`$name`), whose value is behind a method and shown redacted, `ExitCodes` (`$warn`, `$fail`), `Report` (`$status`), the enum `Status` |
| `problem` | the interfaces `Explain` and `Refusal`, `Code` (`$code`, `$status`, `$severity`, `$exit`, `$title`, `$docs`, `$means`, `$index`, `$retired`), `Problem` (`$code`, `$what`, `$means`, `$todo`, `$retryAfter`, `$cause`, `$status`, `$severity`, `$state`, `$exit`), `Remedy` (`$action`, `$place`), `Step` (`$name`, `$came`, `$because`, `$lasting`), `Repeated` (`$problem`, `$times`, `$said`), `Retry` (`$attempts`, `$backoff`), the enums `Severity`, `State` and `Came` |
| `sse` | `Limits`, `Event` (`$name`, `$id`), `Parser`, `Reconnect` (`$lastEventId`, `$retry`), `Frame`, `SseError` (`$reason`, `$limit`), which implements `Problem\Explain` where the build carries `problem`, the enum `Reason` |
| `socket` | `Frames` (`$over`), which reads a server's frames or, made by `fromClient()`, a client's, `Arrived` (`$kind`, `$length`, `$code`), `Frame` and `Close`, of static members alone, `Handshake` (`$protocols`, `$most`, `$cleartext`), which hands its URL over as a `SecretText` and shows it withheld, `Place` (`$secured`, `$host`, `$port`, `$authority`), `Dial` (`$host`, `$address`, `$addresses`, `$port`, `$opensSecured`, `$allowsCleartext`), `Received` (`$kind`, `$length`, `$code`), which shows its length alone, `FrameError` (`$reason`, `$closeCode`, `$why`), `NotASocket` and `NotADial` (`$reason`), each of which implements `Problem\Explain` where the build carries `problem`, the enums `Opcode`, `ReceivedKind`, `FrameFault`, `NotASocketKind` and `NotADialKind` |
| `egress` | `Policy` (`$outward`, `$connect`, `$idle`, `$pins`), each of whose settings answers a new policy and which shows no proxy URL or key, and whose `dialing()` judges a `Socket\Dial` for the application's own client, `Inward` (`$reason`), why it is not made, `ProxyAt` (`$host`, `$port`, `$secured`), which hands who asks over as a `SecretText`, `NotAHost` (`$place`, `$at`, `$reason`), `NotAPinList` (`$reason`, `$listLine`), `NotAProxy` (`$reason`), and with `egress-tokio`, `WebSocket`, which blocks each call and shows its URL withheld, and `BuildError` (`$reason`), each refusal implementing `Problem\Explain` where the build carries `problem`, the enums `Outward`, `InwardKind`, `ProxyFault` and `BuildKind` |
| `yaml` | `Yaml`, `Edit`, `Tree`, `Limits`, `Options` (`$limits`, `$values`, `$tags`, `$mergeKeys`, `$quoting`), `Document`, `Node` (`$kind`, `$at`, `$tag`, `$style`), `Sequence`, `Mapping`, `Key` (`$at`), `YamlError` (`$reason`, `$at`, `$textLine`, `$limit`), which implements `Problem\Explain` where the build carries `problem`, the enums `Style`, `MergeKeys`, `Quoting` and `Reason` |
| `toml` | `Toml`, a file edited in place, reached through `text()` alone, `Value` (`$kind`), what it says behind `said()`, `number()`, `flag()`, `items()` and `entries()`, `Limits`, `TomlError` (`$reason`, `$at`, `$fileLine`, `$column`, `$fix`), its key path behind `path()`, which implements `Problem\Explain` where the build carries `problem`, the enum `Reason`, and the enums `ValueKind` and `Spelt`, made at startup for their case `Bool` |
| `schedule` | `Cron`, `Wall` (`$year`, `$month`, `$day`, `$hour`, `$minute`, `$second`), `Schedule` (`$cron`, `$zone`), `Interval` (`$minutes`), `Fires`, an `Iterator`, `Stretch` (`$start`, `$end`), `Quiet` (`$from`, `$to`, `$zone`), `Days`, `Part` (`$days`, `$hours`), `Weekly` (`$parts`, `$zone`), `ScheduleError` (`$reason`, `$field`), which implements `Problem\Explain` where the build carries `problem`, the enums `Field`, `Gap` and `Reason` |
| `codegen` | `Style` (`$quote`, `$ascii`), `Indent` (`$spaces`), `Writer`, each of whose calls answers the writer itself, with `inert()` and `span()` for a doc comment's text and `property()` for a TypeScript property's name, `Generator` (`$language`), `File` (`$path`), `Collision` (`$name`, `$within`, `$first`, `$second`), `Scope` (`$language`, `$place`, `$folds`), `Named` (`$name`, `$wanted`, `$first`), `Collided`, `Shown`, `Unread` (`$path`) and `Unnamed` (`$name`, `$source`, `$first`, `$most`), which implement `Problem\Explain` where the build carries `problem`, the enum `Language`, whose cases have methods and which takes `named`'s `Casing`, the enums `Place` and `Quote` |
| `crypto` | `Parts` (`$framing`), `Digest`, `Bucket`, `Encoding`, `SharedKey` (`$name`), `SealingKey` (`$name`), `BoxPrivateKey` (`$name`), `AgreementPrivateKey` (`$name`) and `AuthSecret` (`$name`), each of which shows its redaction and leaves its bytes only through `exposeBytes()`, `BoxPublicKey`, `AgreementPublicKey`, `Subscription` (`$public`), whose `auth()` is its secret, `Sealing` (`$purpose`, `$bound`, `$cipher`), `Coding` (`$recordSize`, `$keyId`), `Coded` (`$salt`, `$coding`, `$records`), `PrivateKey` (`$name`), which shows its redaction and leaves its bytes only through `exposePkcs8()` and `exposePem()`, `PublicKey`, `CoseKey`, `Jwk`, which shows its key's redaction and writes its public half alone, `JwkSet`, which shows how many keys it holds, `Limits`, `Jws`, whose `compact()` and `sign()` are `Secret`s, `Compact`, a token, which shows the algorithm and the key it names alone, `Claims`, which show their names alone and whose `written()` is a `Secret`, `JwsError` (`$reason`), which implements `Problem\Explain` where the build carries `problem`, `Key`, `Signer` and `Verifier`, `KeyError` (`$reason`, `$name`) and `CryptoError` (`$reason`, `$name`), which implement `Problem\Explain` where the build carries `problem`, `DrawError` (`$reason`), `Tag` (`$class`, `$constructed`, `$number`), `DerElement` (`$tag`), which shows its tag and its length alone, as its `content()` may be a private key's, `DerReader`, `Der`, `Pem` (`$label`, `$der`), whose `armourPrivate()` writes a key's block into a `Secret`, `PemError` (`$reason`), which implements `Problem\Explain` where the build carries `problem`, `Certificate`, which shows its names and its dates, `Name`, `Attribute`, `Extension`, `BasicConstraints`, `AlternativeName`, `NameConstraints`, `RevocationList`, which shows when it is good and how many certificates it takes back, `Check`, `Named`, `SelfSigned`, `Network`, `SelfSignedAuthority`, `Authority`, which shows its key's redaction, `X509Error`, `ChainError` and `MadeError` (`$reason`), which implement `Problem\Explain` where the build carries `problem`, `VapidKey`, which shows its public half and its private half's redaction, `Subject`, `VapidClaims`, `Vapid`, whose `token()` is a `Secret` and whose `authorization()` a `SecretText`, `VapidError` (`$reason`), which implements `Problem\Explain` where the build carries `problem`, `Hashing`, held to the floor unless `belowFloor()` says otherwise, `PasswordLimits`, `PasswordHash`, which shows how it was made alone and whose `written()` is a `Secret`, `PasswordError` (`$reason`), which implements `Problem\Explain` where the build carries `problem`, and, where the build carries `crypto-rustcrypto`, `Bundling`, which shows its password's redaction, `Pkcs12`, whose `bundled()` is a `Secret`, `BundleError` (`$reason`), `Unbundling`, which shows its password's redaction, `Unbundled`, which shows its key's redaction, and `UnbundleError` (`$reason`), the enums `Hash`, `Algorithm`, `KeyKind` and `Curve`, whose cases have methods, and the enums `Framing`, `Cipher`, `Reason`, `Failure`, `DrawReason`, `TagClass`, `PemReason`, `JwsReason`, `Reading`, `Purpose`, `NameKind`, `X509Reason`, `ChainReason`, `MadeReason`, `VapidReason`, `PasswordReason`, `BundleReason`, `OldAlgorithm` and `UnbundleReason`. A signature is made and checked, a chain of certificates checked and a certificate signed and a value sealed with aws-lc, and a box, an agreement, a push message and a coded body with RustCrypto, each drawing from the `Random\Randomizer` handed over or from `random_bytes()` |
| `locale` | `Tag`, `Range`, `Languages`, `AcceptLanguage`, `TagError` (`$reason`, `$subtag`), the enums `Fault`, `Direction` and `Spelling`, whose cases read and write |
| `statement` | `Options` (`$year`, `$limits`), `Reader`, `Statement`, `Unreadable` (`$reason`), the enum `Format`, whose static `named()` and `detect()` name a format |
| `trace` | `TraceState`, `SpanContext` (`$traceId`, `$spanId`, `$sampled`, `$remote`), `Limits` (`$records`, `$batch`, `$attributes`, `$value`, `$waitMs`, `$series`, `$bytes`), `Scope` (`$name`, `$version`), `Endpoint` (`$encoding`, `$host`), `Export` (`$signal`, `$records`, `$host`, `$method`, `$most`), `Answer`, `Tracer`, `Span`, `Meter` (`$temporality`), `Counter` (`$name`), `Histogram` (`$name`), `Logger`, `TraceparentError` (`$reason`), `TraceStateError` (`$reason`), `ExportError` (`$reason`, `$records`, `$mayPass`, `$status`) |
| `messageformat` | `Message`, `Formatter`, `Formatted`, `Number`, `PluralRules`, `Samples` (`$integers`, `$moreIntegers`, `$decimals`, `$moreDecimals`), `Sample` (`$first`, `$last`), `PluralForms`, `FunctionError` (`$reason`), `Unreadable` (`$errors`), `Unevaluable` (`$reason`), `Pseudo`, `PseudoRefused` (`$reason`), the interface `MessageFunction` |
| `codeowners` | `Codeowners` (`$forge`), `Rule` (`$line`, `$pattern`, `$negated`, `$section`, `$optional`, `$approvals`), `Owner` (`$kind`, `$written`), `Section` (`$name`, `$optional`), `Skipped` (`$line`, `$reason`, `$because`, `$by`), `Ownership`, `Limits`, `CodeownersError` (`$reason`, `$found`, `$most`), which implements `Problem\Explain` where the build carries `problem`, the enums `Forge`, `OwnerKind`, `SkippedReason` and `Reason` |
| `ical` | `Calendar`, `Component` (`$name`, `$line`), `Property` (`$name`, `$line`), `Param` (`$name`), `When` (`$form`, `$year`, `$month`, `$day`, `$hour`, `$minute`, `$second`), `Duration` (`$negative`, `$days`, `$seconds`), `Period`, `Rule` (`$frequency`, `$interval`, `$count`, `$until`, `$weekStart`), `ByDay` (`$weekday`, `$ordinal`), `Event`, `Rdate`, `Alarm`, `Trigger` (`$offset`, `$related`, `$moment`), `FreeBusy`, `BusyPeriod` (`$kind`, `$from`, `$until`), `Busy` (`$unread`, `$cutShort`), `Window` (`$from`, `$until`), `Events` (`$unread`), `Expansion` (`$unread`, `$cutShort`), `Occurrence`, `Alarms` (`$unread`, `$cutShort`), `Firing` (`$at`, `$index`, `$repeat`), `Text`, of static members alone, `Limits`, each value of a calendar behind a method, `IcalError` (`$reason`, `$fileLine`, `$most`), which implements `Problem\Explain` where the build carries `problem`, and the enums of the words RFC 5545 writes |
| `config` | `Dotenv`, `DotenvValue` (`$refers`, `$inherits`), `Ini`, `IniValue` (`$kind`), `Php`, `PhpValue` (`$kind`), each value of a file behind a method, `Path`, of static members alone, `Regions`, `Marker`, `Checked` (`$standing`), `Limits`, `ConfigError` (`$reason`, `$at`, `$fileLine`, `$column`, `$fix`), whose setting is behind a method and which implements `Problem\Explain` where the build carries `problem`, the enums `Format`, `IniKind`, `PhpKind` and `Standing` |
| `ci` | `IdToken` and `Log`, of static members alone, `LogLine`, `Annotation`, `OutputError` (`$reason`), `Ask` (`$audience`, `$variable`, `$serviceConnection`), `Asking` (`$ci`), whose address and token are the `Secret`s of its `Http\Request`, `IdTokenError` (`$reason`, `$ci`, `$status`, `$most`, `$fault`), whose `answered()` is what the CI said and which implements `Problem\Explain` where the build carries `problem`, the enums `Ci`, `IdTokenReason`, `Level` and `OutputFault` |
| `token` | `Signing` (`$id`) and `Keys` (`$size`), which show none of their keys, `Mint` (`$purpose`, `$lasts`, `$subject`, `$issuer`, `$audience`), `Minted` (`$hash`, `$issued`, `$expires`) and `Token` (`$hash`), whose token leaves through `expose()` alone, `Expect` (`$purpose`, `$leeway`, `$issuer`, `$audience`), `Claims` (`$keyId`, `$purpose`, `$issued`, `$expires`, `$subject`, `$issuer`, `$hash`, `$spend`), `Spend` (`$hash`, `$until`), `Hash` (`$hex`), `Codes` (`$length`), `Code`, whose digits leave through `expose()` alone, `MintedCode` (`$kept`), `KeptCode`, `Totp` (`$length`), whose secret leaves through `base32()` and `uri()` as a `Secret`, `TokenError` (`$reason`, `$refused`, `$failure`), which implements `Problem\Explain` where the build carries `problem`, and the enum `Reason` |
| `activitypub` | `Ids` (`$http`, `$ports`), `Limits`, `Rules` (`$ids`, `$limits`, `$context`, `$media`), `Media` and `Document`, of static members alone, `Actor` (`$id`, `$kind`, `$preferredUsername`, `$name`, `$inbox`, `$sharedInbox`, `$outbox`, `$followers`, `$following`, `$keys`), `ActorKey` (`$id`, `$owner`, `$pem`), `Key`, of static members alone, `Owned` (`$keyId`, `$actor`, `$key`), `Claimed` (`$keyId`, `$owner`), `Activity` (`$kind`, `$id`, `$actor`, `$object`), `ActivityObject` (`$id`, `$kind`, `$actor`, `$object`), `Inbox` (`$host`), `Signed` (`$keyId`), whose headers and body no dump shows, `Verified` (`$actor`, `$activity`, `$name`), `Outbox`, of static members alone, whose `sign()` takes a `Crypto\PrivateKey` no trace shows, `Outcome` (`$kind`, `$retryAfter`, `$status`), under `WebFinger\` `Account` (`$user`, `$host`), `Resource` (`$host`, `$account`), `Asked` (`$resource`, `$rels`), `Link` (`$rel`, `$kind`, `$href`, `$template`) and `Jrd` (`$subject`, `$aliases`, `$links`), under `NodeInfo\` `Located` (`$version`, `$href`), `Software` (`$name`, `$version`, `$repository`, `$homepage`), `Usage` (`$users`, `$activeHalfYear`, `$activeMonth`, `$localPosts`) and `NodeInfo` (`$version`, `$software`, `$protocols`, `$openRegistrations`, `$usage`, `$nodeName`), `ActivityPubError` (`$reason`, `$status`, `$most`), which implements `Problem\Explain` where the build carries `problem`, the enums `Reason` and `OutcomeKind`, and the enum `Context`, made at startup as a case of it is a parameter's default |
| `gateway` | `GatewayError` (`$reason`, `$offset`, `$closeCode`, `$status`, `$said`, `$retryAfter`), which implements `Problem\Explain` where the build carries `problem`, `Lost` (`$kind`, `$code`, `$status`, `$said`, `$unanswered`), `Limits`, the enums `Reason` and `LostKind`, under `Discord\` `Identify` (`$intents`), `Settings`, `Resumable` (`$sequence`, `$url`), whose session id leaves through `sessionId()` alone, `Dispatch` (`$name`, `$sequence`), whose data leaves through `data()` alone, `Effect` (`$act`, `$url`, `$code`, `$dispatch`, `$lost`, `$wait`, `$error`), whose frame is a `SecretText`, `Session`, which takes the bot's token and each frame as `SensitiveParameter`s no trace shows, and the enum `Act`, and under `Slack\` `Settings`, `Envelope` (`$id`, `$kind`, `$acceptsResponsePayload`, `$retryAttempt`, `$retryReason`), whose payload leaves through `payload()` alone, `Effect` (`$act`, `$link`, `$code`, `$connections`, `$envelope`, `$lost`, `$wait`, `$error`), whose address and frame are `SecretText`s, `Session`, which takes the app-level token and each frame as `SensitiveParameter`s, and the enum `Act` |
| `mail` | `Address` (`$local`, `$domain`, `$ascii`), `Mailbox` (`$name`, `$address`), `MessageId` (`$id`), `Mail`, of static members alone, `Recipients` (`$to`, `$cc`, `$bcc`), `Envelope` (`$from`, `$to`), `Attachment` (`$filename`, `$mediaType`, `$contentId`), whose bytes leave through `content()` alone, `Message`, whose subject, bodies and fields no dump shows, `Written` (`$envelope`), whose message leaves through `text()` alone, `Auth` (`$mechanism`, `$username`), which takes its password or token as a `SensitiveParameter`, `Reply` (`$code`, `$enhanced`, `$transient`), whose words leave through `lines()` alone, `Replies`, `Step` (`$next`, `$reply`, `$error`), whose line is a `SecretText`, `Dialogue`, `MailError` (`$reason`, `$stage`, `$code`, `$enhanced`, `$recipient`, `$bytes`, `$most`, `$transient`), the enums `Reason`, `Stage`, `Opening`, `Mechanism` and `Next`, and under `Vendors\` `Api` (`$provider`, `$base`), which shows no credential, `Extras`, `Sent` (`$provider`, `$id`, `$thread`), `InTurn`, `Waiting` (`$api`, `$refusals`), whose request leaves through `request()` alone, `Outcome` (`$sent`, `$refusals`, `$perhapsSent`), `VendorError` (`$reason`, `$provider`, `$status`, `$code`, `$retryAfter`, `$count`, `$most`, `$unanswered`, `$readBack`, `$transient`, `$elsewhere`, `$perhapsTaken`), whose `answered()` is what the provider said, the enums `Provider` and `Reason`; each error implements `Problem\Explain` where the build carries `problem` |
| `oauth` | `Client` (`$id`), which takes its secret or assertion as a `SensitiveParameter`, `TokenType`, of constants alone, `Exchange`, `Grant`, whose credentials no dump shows, `Preview` (`$method`, `$url`, `$headers`, `$body`), `Token` (`$tokenType`, `$expiresIn`, `$scope`, `$issuedTokenType`), whose tokens leave through `accessToken()`, `refreshToken()` and `idToken()` alone, `Held`, `Assertion`, `Verifier` and `State`, whose text leaves through `secret()` alone, `Authorization`, `DeviceAuthorization`, `Device` (`$verificationUri`, `$expiresIn`, `$interval`), whose codes leave through methods alone, `Polling` (`$interval`), `Revocation`, `Metadata` (`$issuer`, `$authorizationEndpoint`, `$tokenEndpoint`, `$jwksUri`, `$pkce`, `$issParameter`), `ProviderKeys` (`$issuer`, `$jwksUri`), `ProviderMetadata` (`$issuer`, `$url`), `TokenForm`, `AccessTokens` (`$issuers`), `AccessToken` (`$issuer`, `$audiences`, `$clientId`, `$issued`, `$expires`, `$scopes`, `$roles`, `$groups`, `$entitlements`), `Introspector`, `ProtectedResource` (`$metadataUrl`, `$resource`, `$authorizationServers`, `$scopes`, `$bearerMethods`, `$name`), `BearerChallenge` (`$status`), `OAuthError` (`$reason`, `$status`, `$code`, `$number`, `$retryAfter`, `$mostBytes`, `$fault`, `$endpoint`, `$failure`), `Refused` (`$reason`, `$fault`, `$unchecked`), the enums `Reason`, `RefusedKind`, `Encoding`, `WellKnown`, whose cases have methods, and `BearerFault`, and under `Vendors\` `Tenant` (`$text`, `$kind`, `$one`), `Microsoft`, `Google`, `Keycloak`, `Auth0` and `Okta`, of static members alone, `Instance` (`$forge`, `$base`, `$authorizeUrl`, `$tokenUrl`, `$deviceAuthorizationUrl`, `$revocationUrl`, `$tokenInfoUrl`, `$issuer`), `TokenInfo` (`$owner`, `$scopes`, `$expiresIn`, `$application`, `$created`), the enums `Cloud`, `TenantKind` and `Forge`; where the engine asks a server, it sends through a callable the caller hands it, and each error implements `Problem\Explain` where the build carries `problem` |
| `webpush` | `Endpoint` (`$origin`, `$host`, `$service`), which leaves through `expose()` alone, `Subscription`, whose endpoint and keys leave through `endpoint()` and `keys()`, `Topic` (`$text`), `Message` (`$ttl`, `$urgency`, `$topic`, `$padding`), whose payload leaves through `payload()` alone, `Sender` (`$lifetime`), whose key leaves through `key()` alone, `Answer` (`$kind`, `$status`, `$retryAfter`), `WebPushError` (`$reason`, `$keyReason`, `$failure`), which implements `Problem\Explain` where the build carries `problem`, and the enums `Reason`, `Urgency`, `AnswerKind` and `PushService` |
| `crawl` | `Robots` (`$availability`, `$sitemaps`, `$cut`, `$skipped`), `Agent` (`$named`, `$crawlDelay`), `Verdict` (`$allowed`, `$by`, `$rule`), `Rule` (`$allows`, `$pattern`, `$line`), `Limits`, `Sitemap` (`$isIndex`, `$entries`, `$skipped`), `Entry` (`$loc`, `$lastmod`, `$changefreq`, `$priority`, `$images`), `SitemapError` (`$reason`, `$at`, `$sitemapLine`, `$limit`), `WriteError` (`$reason`, `$entry`, `$limit`), each of which implements `Problem\Explain` where the build carries `problem`, the enums `Availability`, `Grouping`, `By`, `Reason` and `WriteReason` |
| `jsonld` | `Page` (`$blocks`, `$stop`), `Block` (`$start`, `$end`), `Skipped` (`$block`, `$reason`, `$at`, `$textLine`, `$limit`), `Stop` (`$at`, `$pageLine`), which implements `Problem\Explain` where the build carries `problem`, `Node` (`$block`, `$depth`, `$start`, `$end`), `Limits`, `Options`, `Duration` (`$seconds`, `$nanoseconds`), `Script`, `DurationError` (`$reason`), which implements `Problem\Explain` too, the enum `DurationReason`; a text that is not JSON is refused with `json`'s `JsonError` |

An enum's methods are methods of its cases, as `Vendor::Stripe->scheme()`
and `Spelling::Posix->read('pt_BR')`. A refusal has the same class, message
and code whichever call made it, and an application makes one with the
same constructor and factories the extension does, in the engine's words.

Every refusal is a `Problem\Refusal` where the build carries `problem`: its
`kind()` is the name of what is wrong that every language shares, so one
handler matches on it for any component. A refusal that has a reason of its
own holds it as `$reason`, its enum's case where it has one.

The classes of `sse` follow the crate's. `Parser::feed()` answers the
events a chunk completed. Where the chunk passes a limit it throws an
`SseError`, and the events it completed before that place are handed once
by `Parser::beforeRefusal()`, as the crate leaves them on its list.

An event's data is behind `data()`, as a server may put a token in it, and
a frame shows nothing it carries but by `write()`.

The classes of `socket` follow the crate's. `Frames::feed()` answers what
arrived whole, and where a frame is refused it throws a `FrameError`; what
arrived before is handed once by `Frames::beforeFault()`.

`Lunarlight\Egress\WebSocket` opens through `egress-tokio`, the adapter a
Rust program takes, and blocks each call until it is done
([websockets-in-php.md](../../.docs/guides/websockets-in-php.md)).

Each refusal of an engine implements `Problem\Explain` where the build
carries `problem`, one an application constructs too: it keeps the
engine's own error, which holds no secret.

The classes of `trace` follow the crate's. A `Tracer`, a `Meter` and a
`Logger` are each made with a `Redactor`, which every text they are told
passes through. Each holds what it is told until `take()` writes it as an
`Export`, the request the application's client sends to the `Endpoint`.

`settle()` counts what its `Answer` says came of it, and `flush()` does
both through a callable.

An endpoint's address and its headers are `Secret`s, and an endpoint and an
export show the encoding and the host alone, in `var_dump()` as anywhere.

Each method that reads the time takes a clock as webhook's do, PHP's own
where it is left out, and `Tracer::begin()` draws a span's ids from a
`Random\Randomizer`, or `random_bytes()`.

The classes of `statement` and `messageformat` follow the crate's API in
the style of the others. What the engine answers in a struct is an array
with the names of its fields.

A statement that cannot be read is an `Unreadable`, an
`UnexpectedValueException` only the extension makes, with its `kind`. A
statement that does not add up is no exception: `Statement::check()`
answers `['unbalanced' => ['difference' => …]]` beside its other verdicts,
as the crate and the TypeScript package do.

Only the extension makes a message's refusals:

- a message that cannot be read is an `Unreadable`, an
  `InvalidArgumentException` with every error as `errors`;
- an expression of gettext that has no value for a count is an
  `Unevaluable`, a `RuntimeException` of its `kind`;
- options of a `Pseudo` past their bounds, and a message it would write
  too long, are a `PseudoRefused`, an `InvalidArgumentException` of its
  `kind`.

`Pseudo::write()` takes a message of MF1 or MF2, and `Pseudo::laravel()` a
plain message of Laravel, whose segments it writes one by one.

`PluralRules::samples()` answers each category's `Samples`, each number or
range of them a `Sample` as CLDR writes it.

The classes of `cassette` take `http`'s. A `Recorder` hands each
`Http\Request` to the application's client, a callable, and records the
`Http\Response` it answers. An `Http\HttpError` the client throws is
recorded as the way the request went and thrown on as it is; whatever else
it throws leaves the request out. A request no client sends is refused
before the client is asked.

A `Formatter` takes an application's functions by their names, each a
`MessageFunction` or a callable that only formats:

- its `format` is given the call, and answers text, or what it resolved to
  with its text or `['error' => …]`;
- its `select` is given a value it said it selects by, the keys of the
  variants and the locale, and answers those it matches, best first, and
  those it finds bad.

A function fails by throwing a `FunctionError`, whose message is its kind,
of one of MF2's five kinds; a number is a `Number`, so that `1.0` stays
`1.0`.

The Composer package `nightworksio/lunarlight`
([`packages/php/lunarlight`](../../packages/php/lunarlight)) declares the
extension's classes, a stub for each component, for an analysis and for an
editor.

`tests/StubTest.php` holds what they declare to what the extension
registers: each class, in the stub of its own component, what it extends
and implements, an enum's cases, the names of the public properties, which
the stubs declare `readonly`, its constants, and each method with its
parameters, whose types a stub may narrow.

A method, a property and a parameter are named in camelCase, as PHP names
them, so a named argument reads `new Ask(serviceConnection: 'c')`.

## Nothing can be printed

What an object of the extension holds that may be a credential is behind
a method, never a property: a plain value is a read-only property, which
every printer shows.

No object can be serialised, and every parameter that may carry a
credential is a `SensitiveParameter`, so no trace shows it;
`tests/StubTest.php` holds each mark to the stubs'.

Each component's `tests/<Component>PrintsNothingTest.php` has a row for
every class of it the extension registers, but its enums and interfaces.
Each is made holding a credential wherever it can hold one, then printed by
each of these, none of which may show it:

- `var_dump`, `print_r`, `var_export` and `debug_zval_dump`;
- `json_encode` and a cast to an array;
- the trace of a call it is handed to.

`serialize` refuses it. A class the extension adds fails
`tests/NothingPrintsTest.php` until it has its row. Each component's
`tests/<Component>NoTraceShowsTest.php` reads the message and the trace of
each refusal a credential is handed in, none of which may show it either.
`tests/SensitiveParametersTest.php` calls every method that takes one, and
holds that the trace of the call withholds it.

A panic, which no code of the extension or of an engine makes on purpose,
is a fault, said in the words of the bridge's `Failure::FAULT`. PHP is thrown an `Error` whose
message is `the library broke off where it panicked`, and nothing the
panic said, which may quote a value it was handed, is thrown or printed.

- Each handler the extension writes itself catches a panic in its body.
- The `Error` ext-php-rs throws for a panic it catches in one of its own
  is said again in those words as PHP throws it.
- The extension's panic hook writes nothing to standard error.

Any other panic of the process, on a thread PHP runs no request on or
within a function another extension registered, the hook hands to the one
that was there before it. Code beside the extension is told of its panics
as it would be without it.

A build with debug assertions, the one the suite loads, carries a few
functions under `Lunarlight\Native\Tests\`. Some panic with a credential,
for `tests/FaultTest.php`, and some meet a fatal error of PHP's, for
`tests/FatalErrorTest.php`. One, which `tests/EnumerationTest.php` calls,
tells what each enum declares beside its cases. A release carries none.

## A fatal error of PHP's ends the request

Past `memory_limit`, out of time, or in a file that does not compile, PHP
ends a request by jumping out of every function that runs. One met in code
of the application's that the extension calls, such as a client, a clock or
a randomizer's engine, drops and wipes what the extension held as it goes,
and the request ends as it does without the extension.

An `exit` in such code ends the request the same way. It is no exception,
and the extension never takes it for what a callable threw.

Memory past `memory_limit` may be asked for as the extension makes its
answer. A PHP with the setting `memory_hard_limit_percent` hands it over and
ends the request after the call, so what the extension held is dropped. Past
the hard limit PHP ends the whole process, with the exit code 137. Unless it
is set, that limit is twice `memory_limit`, and at most 1 GiB above it.

A PHP without that setting jumps straight out, and what the extension held for
that call stays in the process's memory, unwiped, until the worker ends. So
does what a call holds in a fiber that is suspended as the request meets a
fatal error, whichever PHP it is: PHP never ends such a fiber. An `exit`
ends it, and what it held is dropped.

A worker that handles secrets is best ended after so many requests,
as `pm.max_requests` ends one.

## Objects compare by identity

Two objects of the extension are never `==`: an object is equal to itself
alone. So `==` answers as `===` does, `<` and `>` answer false, and
`in_array` without its strict flag finds an object only where that object
is in the list.

An object keeps its state in Rust, and its properties do not show all of
it. A compare of what they show would find two different secrets or two
different addresses equal, and a check written with `==` would pass for
any of them.

Whether two values are alike is a method of the class, where it has one:
`Secret::sameAs`, `Address::same`, `Bound::sameAs`. An object compared with
a value that is no object, such as a string, is compared as PHP compares
any object with it.

PHPUnit's `assertEquals` compares what an object's properties show, not
`==`, so it is no test of whether two objects hold the same.

`src/identity.rs` gives every class the extension registers this compare,
and `tests/IdentityTest.php` holds each class in the table of
`tests/NothingPrintsTest.php` to it.

## Building and installing

It is a Cargo workspace of its own, which depends on the components by
their paths, so that no command of the main workspace needs what it does: PHP 8.4
or later with `php-config`, and libclang, from which ext-php-rs generates
its bindings to PHP.

Its `deny.toml` is the main workspace's, but for the second versions and
the licences that ext-php-rs's build brings. `lunarlight-arch` holds it,
and the crate's dependencies, to the main workspace's rules.

On macOS the build script finds Xcode's libclang through
`DYLD_FALLBACK_LIBRARY_PATH`:

```sh
export DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
cargo build --release --manifest-path bindings/php/Cargo.toml
php -d extension="$PWD/bindings/php/target/release/liblunarlight.dylib" -m   # .so on Linux
```

`build.sh <features>` builds it for release with those features alone and
prints the directory it copied `lunarlight.so` to, under
`target/ext-lunarlight/`: `just ext redact,webhook` or `just ext engines` is
a variant, and `just ext` the default, every component, which is what a
release attaches.

ext-php-rs is used without its default features: `runtime` loads libclang
through `libloading`, which `deny.toml` refuses, so the build links it.

`composer.json` describes the extension to [PIE](https://github.com/php/pie).
It is installed from a release's built archives (`pre-packaged-binary`),
since PIE builds from source with `phpize` alone. Each archive is named:

```text
php_lunarlight-<version>_php<8.4|8.5>-<arm64|x86_64>-<darwin|linux>-<glibc|musl|bsdlibc>[-zts].zip
```

An archive for Linux loads on glibc 2.17 or later, as the Python wheels do:
`build.sh` links it against that one with zig, `glibc.sh` holds every symbol it
takes to it, and a release loads each archive there before anything is
published, in a PHP built on that system (`oldest.sh`). A library you build
yourself needs the glibc of the machine you build it on.

A thread-safe (ZTS) PHP on Linux takes the archive named with `-zts`, built
against one. macOS's archives are for a PHP that is not thread-safe, and
Windows is not built.

## Tests

`just php-ext` runs the workspace's gates through
`.github/scripts/php-ext.sh`: formatting, clippy, `cargo deny` over bans,
licences and sources, PHPStan over the tests and the stubs, and the suite,
`cargo test`. Its advisories are `.github/scripts/advisories.sh`'s, which
reads every lockfile.

The suite is PHP's, and its Rust tests, `tests/suite.rs`, run it with the
library cargo built for the test, the default build a release carries. So
`cargo llvm-cov` measures what the PHP tests run of the extension, and
`cargo mutants` asks them to catch each mutant of it.

The PHP tests of the group `slow`, which take minutes where the rest take a
moment, are a Rust test of their own, which a run for each mutant leaves
out: a quick test holds what they hold.

A mutant is answered by the first test that fails, so its run is a third
Rust test, ignored unless `.cargo/mutants.toml` asks for it, which ends
there. The other two run every test and tell each that fails. A mutant is
built by the `mutants` profile, which is `dev` without debug information.

Each runs `vectors.sh` with that library. It checks that PHP loads it and
that every component it carries registers the main workspace's version,
which each component's manifest takes. It then runs the tests under
`tests/` with the extension loaded:

- the vectors of every component it carries, answered by its native
  classes as the crates' own runners answer them;
- the tests above.

They run on tools of their own, which `tests/tools.sh` installs from
`tests/composer.json`, with what they share in `tests/Support/`. They load
no Composer package of this repository: `tests/NoPackageTest.php` fails
where a class or a file of one is in reach.

`library.sh` builds the library `vectors.sh` loads where it is run by
itself, and prints where it is. Where `LUNARLIGHT_PHP_EXTENSION` names one
already built, it builds nothing.
