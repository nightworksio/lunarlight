//! The glue of the bindings kept thin. The wasm module's `js.rs` with its
//! modules under `js/`, and every file of the PHP extension's `src`, of the
//! Python extension's, of the C ABI's and of the WIT component's, turn a
//! host's values into what `lunarlight-bridge` takes and back, and the
//! bridge holds every branch,
//! under the workspace's suite, coverage floor and mutants. The wasm glue
//! compiles for wasm32 alone, so the host's suite never runs it, and its
//! mutants are tested by its vectors through every engine's module
//! (`.cargo/mutants-wasm.toml`); what holds it besides is that each of its
//! files stays too short to hide a branch of its own. The
//! extension's glue is a workspace of its own, whose suite, floor and
//! mutants (`.github/scripts/php-ext.sh`) hold it besides, and the Python
//! extension's is held by the tests of the packages over it
//! (`packages/python`). The C ABI's is held by its calls tests, which Miri
//! runs besides, and by the bridge's runners answering every vector through
//! it. The WIT component's is held as the wasm module's is, by the bridge's
//! runners answering every vector through it, under wasmtime. A cap per file
//! says how short, so a decision that grows in the glue shows as a file past
//! its cap, and moves into the bridge.
//!
//! The glue of both extensions names every result `Result`, PHP's as
//! `Result<T, PhpException>` and Python's as its own `Result<T>`, and never
//! by ext-php-rs's `PhpResult` or `PyO3`'s `PyResult`: cargo-mutants knows a
//! result by its name alone, so behind such an alias it makes replacements
//! that never compile, and none of the `Ok(…)` mutants that test what a call
//! answers.

use std::fs;
use std::path::{Path, PathBuf};

use crate::held::held;

/// Each glue file and the most lines it may have. A cap is the file's
/// length when it was set, rounded up to the next fifty, and fifty more:
/// room for a method that turns one more value, or a doc that says more,
/// and none for a parser or a rule. A new glue file takes a row of its own,
/// and a file past its cap is split, or gives its decisions to the bridge,
/// before its cap is raised. One that turns values alone, and grew with what
/// its feature carries, is raised to the next fifty and no further.
const CAPS: &[(&str, usize)] = &[
    ("bindings/c/src/abi.rs", 700),
    ("bindings/c/src/abi/handles.rs", 250),
    ("bindings/c/src/abi/hook.rs", 150),
    ("bindings/c/src/abi/sends.rs", 150),
    ("bindings/c/src/abi/tests.rs", 450),
    ("bindings/c/src/cassette.rs", 350),
    ("bindings/c/src/cloudevents.rs", 150),
    ("bindings/c/src/doctor.rs", 250),
    ("bindings/c/src/egress.rs", 200),
    ("bindings/c/src/hls.rs", 200),
    ("bindings/c/src/http.rs", 200),
    ("bindings/c/src/lib.rs", 400),
    ("bindings/c/src/locale.rs", 650),
    ("bindings/c/src/messageformat.rs", 500),
    ("bindings/c/src/messageformat/pseudo.rs", 200),
    ("bindings/c/src/openid.rs", 300),
    ("bindings/c/src/problem.rs", 150),
    ("bindings/c/src/redact.rs", 500),
    ("bindings/c/src/redact/learned.rs", 500),
    ("bindings/c/src/schedule.rs", 250),
    ("bindings/c/src/secret.rs", 350),
    ("bindings/c/src/session.rs", 150),
    ("bindings/c/src/statement.rs", 200),
    ("bindings/c/src/task.rs", 150),
    ("bindings/c/src/token.rs", 300),
    ("bindings/c/src/trace.rs", 700),
    ("bindings/c/src/trace/logger.rs", 250),
    ("bindings/c/src/trace/meter.rs", 350),
    ("bindings/c/src/versions.rs", 150),
    ("bindings/c/src/webauthn.rs", 250),
    ("bindings/c/src/webhook.rs", 300),
    ("bindings/c/src/webhook/bot_framework.rs", 150),
    ("bindings/c/src/webhook/sign.rs", 150),
    ("bindings/php/src/activitypub/actor.rs", 400),
    ("bindings/php/src/activitypub/document.rs", 300),
    ("bindings/php/src/activitypub/error.rs", 300),
    ("bindings/php/src/activitypub/inbox.rs", 300),
    ("bindings/php/src/activitypub/mod.rs", 150),
    ("bindings/php/src/activitypub/nodeinfo.rs", 400),
    ("bindings/php/src/activitypub/outbox.rs", 250),
    ("bindings/php/src/activitypub/rules.rs", 300),
    ("bindings/php/src/activitypub/webfinger.rs", 400),
    ("bindings/php/src/asked.rs", 150),
    ("bindings/php/src/at.rs", 100),
    ("bindings/php/src/backoff/breaker.rs", 500),
    ("bindings/php/src/backoff/bucket.rs", 350),
    ("bindings/php/src/backoff/kept.rs", 200),
    ("bindings/php/src/backoff/mod.rs", 500),
    ("bindings/php/src/calling.rs", 250),
    ("bindings/php/src/cases.rs", 250),
    ("bindings/php/src/cassette/errors.rs", 300),
    ("bindings/php/src/cassette/mod.rs", 100),
    ("bindings/php/src/cassette/recorded.rs", 350),
    ("bindings/php/src/cassette/recorder.rs", 300),
    ("bindings/php/src/cassette/replay.rs", 200),
    ("bindings/php/src/cassette/scrub.rs", 250),
    ("bindings/php/src/cbor/error.rs", 250),
    ("bindings/php/src/cbor/item.rs", 350),
    ("bindings/php/src/cbor/mod.rs", 300),
    ("bindings/php/src/ci/error.rs", 250),
    ("bindings/php/src/ci/id_token.rs", 300),
    // Two objects, a log's line and an annotation with its six settings, and
    // the refusal of an output, each call handed to the crate.
    ("bindings/php/src/ci/log.rs", 300),
    ("bindings/php/src/ci/mod.rs", 150),
    ("bindings/php/src/clock.rs", 250),
    ("bindings/php/src/cloudevents/errors.rs", 150),
    ("bindings/php/src/cloudevents/event.rs", 400),
    ("bindings/php/src/cloudevents/limits.rs", 150),
    ("bindings/php/src/cloudevents/message.rs", 150),
    ("bindings/php/src/cloudevents/mod.rs", 100),
    ("bindings/php/src/codegen/collided.rs", 200),
    // Each setting of the crate's generator is a method, and a grammar of the
    // caller's is asked of each file.
    ("bindings/php/src/codegen/generate.rs", 400),
    ("bindings/php/src/codegen/language.rs", 450),
    ("bindings/php/src/codegen/mod.rs", 150),
    ("bindings/php/src/codegen/model.rs", 300),
    ("bindings/php/src/codegen/scope.rs", 350),
    ("bindings/php/src/codegen/shown.rs", 150),
    ("bindings/php/src/codegen/writer.rs", 300),
    ("bindings/php/src/codeowners/error.rs", 200),
    ("bindings/php/src/codeowners/file.rs", 200),
    ("bindings/php/src/codeowners/limits.rs", 250),
    ("bindings/php/src/codeowners/mod.rs", 150),
    ("bindings/php/src/codeowners/rule.rs", 400),
    ("bindings/php/src/config/dotenv.rs", 250),
    ("bindings/php/src/config/error.rs", 200),
    ("bindings/php/src/config/ini.rs", 400),
    ("bindings/php/src/config/limits.rs", 150),
    ("bindings/php/src/config/mod.rs", 150),
    ("bindings/php/src/config/path.rs", 200),
    ("bindings/php/src/config/php.rs", 350),
    ("bindings/php/src/config/region.rs", 250),
    ("bindings/php/src/crawl/error.rs", 300),
    ("bindings/php/src/crawl/limits.rs", 250),
    ("bindings/php/src/crawl/mod.rs", 100),
    ("bindings/php/src/crawl/robots.rs", 450),
    ("bindings/php/src/crawl/sitemap.rs", 250),
    ("bindings/php/src/crypto/algorithm.rs", 550),
    ("bindings/php/src/crypto/authority.rs", 200),
    ("bindings/php/src/crypto/claims.rs", 150),
    ("bindings/php/src/crypto/cose_key.rs", 150),
    ("bindings/php/src/crypto/der.rs", 450),
    ("bindings/php/src/crypto/digest.rs", 400),
    ("bindings/php/src/crypto/draw.rs", 150),
    ("bindings/php/src/crypto/drawn.rs", 150),
    ("bindings/php/src/crypto/encoding.rs", 150),
    ("bindings/php/src/crypto/error.rs", 350),
    ("bindings/php/src/crypto/jwk.rs", 300),
    ("bindings/php/src/crypto/jwk_set.rs", 250),
    ("bindings/php/src/crypto/jws.rs", 350),
    ("bindings/php/src/crypto/jws_error.rs", 200),
    ("bindings/php/src/crypto/key.rs", 300),
    ("bindings/php/src/crypto/made.rs", 300),
    ("bindings/php/src/crypto/mod.rs", 250),
    ("bindings/php/src/crypto/names.rs", 300),
    ("bindings/php/src/crypto/own.rs", 300),
    ("bindings/php/src/crypto/password.rs", 650),
    ("bindings/php/src/crypto/pem.rs", 250),
    ("bindings/php/src/crypto/pkcs12.rs", 400),
    ("bindings/php/src/crypto/private.rs", 450),
    ("bindings/php/src/crypto/public.rs", 350),
    ("bindings/php/src/crypto/push.rs", 450),
    ("bindings/php/src/crypto/revocation_list.rs", 200),
    ("bindings/php/src/crypto/sealed_box.rs", 250),
    ("bindings/php/src/crypto/sealing.rs", 300),
    ("bindings/php/src/crypto/sealing_key.rs", 250),
    ("bindings/php/src/crypto/signing.rs", 200),
    ("bindings/php/src/crypto/unbundled.rs", 400),
    ("bindings/php/src/crypto/vapid.rs", 500),
    ("bindings/php/src/crypto/x509.rs", 750),
    ("bindings/php/src/crypto/x509_error.rs", 450),
    ("bindings/php/src/csv/error.rs", 200),
    ("bindings/php/src/csv/mod.rs", 150),
    ("bindings/php/src/csv/read.rs", 350),
    ("bindings/php/src/csv/write.rs", 150),
    ("bindings/php/src/decoded.rs", 150),
    ("bindings/php/src/doctor/finding.rs", 350),
    ("bindings/php/src/doctor/mod.rs", 150),
    ("bindings/php/src/doctor/report.rs", 250),
    ("bindings/php/src/egress/dialing.rs", 200),
    ("bindings/php/src/egress/errors.rs", 350),
    ("bindings/php/src/egress/inward.rs", 150),
    ("bindings/php/src/egress/mod.rs", 100),
    ("bindings/php/src/egress/policy.rs", 500),
    ("bindings/php/src/egress/websocket.rs", 250),
    ("bindings/php/src/entries.rs", 200),
    ("bindings/php/src/enumeration.rs", 200),
    ("bindings/php/src/enumeration/declared.rs", 100),
    ("bindings/php/src/failure.rs", 450),
    ("bindings/php/src/fault.rs", 400),
    ("bindings/php/src/gateway/discord.rs", 450),
    ("bindings/php/src/gateway/discord_effect.rs", 250),
    ("bindings/php/src/gateway/error.rs", 250),
    ("bindings/php/src/gateway/lost.rs", 200),
    ("bindings/php/src/gateway/mod.rs", 200),
    ("bindings/php/src/gateway/slack.rs", 350),
    ("bindings/php/src/gateway/slack_effect.rs", 300),
    ("bindings/php/src/fault/entries.rs", 150),
    ("bindings/php/src/fault/fatal.rs", 200),
    ("bindings/php/src/glob/captures.rs", 350),
    ("bindings/php/src/glob/error.rs", 250),
    ("bindings/php/src/glob/mod.rs", 100),
    ("bindings/php/src/glob/options.rs", 250),
    ("bindings/php/src/glob/pattern.rs", 250),
    ("bindings/php/src/http/authorization.rs", 300),
    ("bindings/php/src/http/base.rs", 300),
    ("bindings/php/src/http/caching.rs", 300),
    ("bindings/php/src/http/coding.rs", 150),
    ("bindings/php/src/http/conditional.rs", 300),
    ("bindings/php/src/http/cookie.rs", 400),
    ("bindings/php/src/http/csp.rs", 400),
    ("bindings/php/src/http/date.rs", 100),
    ("bindings/php/src/http/errors.rs", 500),
    ("bindings/php/src/http/faults.rs", 250),
    ("bindings/php/src/http/flow.rs", 350),
    ("bindings/php/src/http/form.rs", 200),
    ("bindings/php/src/http/headed.rs", 50),
    ("bindings/php/src/http/headers.rs", 300),
    ("bindings/php/src/http/host.rs", 200),
    ("bindings/php/src/http/idempotency.rs", 150),
    ("bindings/php/src/http/jar.rs", 350),
    ("bindings/php/src/http/link.rs", 350),
    ("bindings/php/src/http/local.rs", 150),
    ("bindings/php/src/http/media.rs", 250),
    ("bindings/php/src/http/method.rs", 100),
    ("bindings/php/src/http/mod.rs", 550),
    ("bindings/php/src/http/multipart.rs", 450),
    ("bindings/php/src/http/next.rs", 200),
    ("bindings/php/src/http/percent.rs", 150),
    ("bindings/php/src/http/poll.rs", 550),
    ("bindings/php/src/http/proxy.rs", 200),
    ("bindings/php/src/http/range.rs", 450),
    ("bindings/php/src/http/reference.rs", 150),
    ("bindings/php/src/http/refused.rs", 100),
    ("bindings/php/src/http/request.rs", 450),
    ("bindings/php/src/http/response.rs", 450),
    ("bindings/php/src/http/retirement.rs", 150),
    // Four enums of PHP's for the crate's, and a method for each header.
    ("bindings/php/src/http/security.rs", 500),
    ("bindings/php/src/http/session.rs", 250),
    ("bindings/php/src/http/shown.rs", 150),
    ("bindings/php/src/http/structured.rs", 300),
    ("bindings/php/src/http/target.rs", 200),
    ("bindings/php/src/http/template.rs", 200),
    ("bindings/php/src/http/unanswered.rs", 300),
    ("bindings/php/src/ical/alarm.rs", 300),
    ("bindings/php/src/ical/busy.rs", 350),
    ("bindings/php/src/ical/calendar.rs", 350),
    ("bindings/php/src/ical/error.rs", 300),
    ("bindings/php/src/ical/event.rs", 500),
    ("bindings/php/src/ical/limits.rs", 200),
    ("bindings/php/src/ical/mod.rs", 150),
    ("bindings/php/src/ical/rule.rs", 300),
    ("bindings/php/src/ical/tree.rs", 300),
    ("bindings/php/src/ical/value.rs", 400),
    ("bindings/php/src/ical/window.rs", 350),
    ("bindings/php/src/ident/codes.rs", 350),
    ("bindings/php/src/ident/error.rs", 300),
    ("bindings/php/src/ident/mod.rs", 150),
    ("bindings/php/src/ident/phone.rs", 300),
    ("bindings/php/src/ident/sums.rs", 150),
    ("bindings/php/src/ident/vat.rs", 300),
    ("bindings/php/src/identity.rs", 200),
    ("bindings/php/src/interface.rs", 150),
    ("bindings/php/src/ip/address.rs", 400),
    ("bindings/php/src/ip/error.rs", 200),
    ("bindings/php/src/ip/mod.rs", 150),
    ("bindings/php/src/ip/range.rs", 200),
    ("bindings/php/src/json/document.rs", 400),
    ("bindings/php/src/json/edit.rs", 500),
    ("bindings/php/src/json/error.rs", 350),
    ("bindings/php/src/json/itemised.rs", 150),
    ("bindings/php/src/json/mod.rs", 150),
    ("bindings/php/src/json/options.rs", 300),
    ("bindings/php/src/json/pointer.rs", 150),
    ("bindings/php/src/json/rpc/mod.rs", 250),
    ("bindings/php/src/json/rpc/read.rs", 450),
    ("bindings/php/src/json/rpc/write.rs", 350),
    ("bindings/php/src/json/tree.rs", 550),
    ("bindings/php/src/json/value.rs", 250),
    ("bindings/php/src/jsonld/duration.rs", 250),
    ("bindings/php/src/jsonld/limits.rs", 200),
    ("bindings/php/src/jsonld/mod.rs", 100),
    ("bindings/php/src/jsonld/node.rs", 200),
    ("bindings/php/src/jsonld/options.rs", 200),
    ("bindings/php/src/jsonld/page.rs", 400),
    ("bindings/php/src/jsonld/script.rs", 150),
    ("bindings/php/src/jsonld/stop.rs", 150),
    ("bindings/php/src/keys.rs", 100),
    ("bindings/php/src/lent.rs", 150),
    ("bindings/php/src/lib.rs", 400),
    ("bindings/php/src/locale.rs", 500),
    ("bindings/php/src/locale/fault.rs", 100),
    ("bindings/php/src/locale/spelling.rs", 200),
    ("bindings/php/src/locale/tag_error.rs", 200),
    ("bindings/php/src/mail/address.rs", 300),
    ("bindings/php/src/mail/api.rs", 550),
    ("bindings/php/src/mail/attachment.rs", 200),
    ("bindings/php/src/mail/dialogue.rs", 450),
    ("bindings/php/src/mail/error.rs", 500),
    ("bindings/php/src/mail/message.rs", 350),
    ("bindings/php/src/mail/mod.rs", 200),
    ("bindings/php/src/mail/reply.rs", 200),
    ("bindings/php/src/mail/turn.rs", 350),
    ("bindings/php/src/mail/vendor_error.rs", 400),
    ("bindings/php/src/mail/writing.rs", 200),
    ("bindings/php/src/merge/error.rs", 150),
    ("bindings/php/src/merge/keyed.rs", 500),
    ("bindings/php/src/merge/mod.rs", 200),
    ("bindings/php/src/merge/text.rs", 250),
    ("bindings/php/src/messageformat.rs", 600),
    // What an application's own function answers, read field by field from
    // PHP's arrays, and each field refused by its name.
    ("bindings/php/src/messageformat/answer.rs", 200),
    ("bindings/php/src/messageformat/function.rs", 350),
    ("bindings/php/src/messageformat/gettext.rs", 250),
    ("bindings/php/src/messageformat/pseudo.rs", 200),
    ("bindings/php/src/messageformat/pseudo/refused.rs", 150),
    ("bindings/php/src/messageformat/samples.rs", 150),
    ("bindings/php/src/messageformat/unreadable.rs", 200),
    ("bindings/php/src/mirrored.rs", 150),
    ("bindings/php/src/module.rs", 200),
    ("bindings/php/src/module/started.rs", 150),
    ("bindings/php/src/named.rs", 250),
    ("bindings/php/src/named/casing.rs", 200),
    ("bindings/php/src/number.rs", 200),
    ("bindings/php/src/oauth/access.rs", 500),
    ("bindings/php/src/oauth/assertion.rs", 200),
    ("bindings/php/src/oauth/authorization.rs", 300),
    ("bindings/php/src/oauth/client.rs", 150),
    ("bindings/php/src/oauth/device.rs", 350),
    ("bindings/php/src/oauth/discovery.rs", 350),
    ("bindings/php/src/oauth/error.rs", 300),
    ("bindings/php/src/oauth/forge.rs", 300),
    ("bindings/php/src/oauth/grant.rs", 450),
    ("bindings/php/src/oauth/introspection.rs", 350),
    ("bindings/php/src/oauth/kept_metadata.rs", 300),
    ("bindings/php/src/oauth/keys.rs", 350),
    ("bindings/php/src/oauth/mod.rs", 200),
    ("bindings/php/src/oauth/posting.rs", 200),
    ("bindings/php/src/oauth/refused.rs", 250),
    ("bindings/php/src/oauth/resource.rs", 350),
    ("bindings/php/src/oauth/revocation.rs", 200),
    ("bindings/php/src/oauth/sending.rs", 200),
    ("bindings/php/src/oauth/token.rs", 250),
    ("bindings/php/src/oauth/vendors.rs", 350),
    ("bindings/php/src/openid/enums.rs", 250),
    ("bindings/php/src/openid/mod.rs", 150),
    ("bindings/php/src/openid/refused.rs", 250),
    ("bindings/php/src/openid/refusing.rs", 300),
    ("bindings/php/src/openid/rules.rs", 400),
    ("bindings/php/src/openid/token.rs", 150),
    ("bindings/php/src/php.rs", 150),
    ("bindings/php/src/polled.rs", 100),
    ("bindings/php/src/problem/beside.rs", 250),
    ("bindings/php/src/problem/code.rs", 400),
    ("bindings/php/src/problem/made.rs", 100),
    ("bindings/php/src/problem/mod.rs", 200),
    ("bindings/php/src/problem/raised.rs", 450),
    ("bindings/php/src/problem/retry.rs", 150),
    ("bindings/php/src/property.rs", 100),
    ("bindings/php/src/prose.rs", 150),
    ("bindings/php/src/redact/alike.rs", 200),
    ("bindings/php/src/redact/checked.rs", 100),
    ("bindings/php/src/redact/checksum.rs", 100),
    ("bindings/php/src/redact/gate.rs", 150),
    // Each value is read from PHP's own arrays into a secret before anything
    // can copy it.
    ("bindings/php/src/redact/given.rs", 100),
    ("bindings/php/src/redact/learned.rs", 400),
    // The keys and the shapes are written for a cassette's scrub beside the
    // crate's own, and a report is an array and an object of PHP's.
    ("bindings/php/src/redact/mod.rs", 400),
    ("bindings/php/src/redact/redactor.rs", 350),
    ("bindings/php/src/redact/reference.rs", 100),
    ("bindings/php/src/redact/refused.rs", 300),
    // The rules are written value by value from PHP's own arguments.
    ("bindings/php/src/redact/rules.rs", 300),
    ("bindings/php/src/redact/sighting.rs", 100),
    ("bindings/php/src/redact/spelling.rs", 100),
    ("bindings/php/src/redact/value.rs", 450),
    ("bindings/php/src/refusal.rs", 300),
    ("bindings/php/src/refusal/kinds.rs", 200),
    ("bindings/php/src/refused.rs", 150),
    ("bindings/php/src/says.rs", 100),
    ("bindings/php/src/schedule/cron.rs", 200),
    ("bindings/php/src/schedule/error.rs", 300),
    ("bindings/php/src/schedule/fires.rs", 250),
    ("bindings/php/src/schedule/interval.rs", 150),
    ("bindings/php/src/schedule/mod.rs", 150),
    ("bindings/php/src/schedule/quiet.rs", 250),
    ("bindings/php/src/schedule/weekly.rs", 350),
    ("bindings/php/src/secret/bound.rs", 500),
    ("bindings/php/src/secret/held.rs", 150),
    ("bindings/php/src/secret/mod.rs", 300),
    ("bindings/php/src/secret/text.rs", 300),
    ("bindings/php/src/secret/withholder.rs", 250),
    ("bindings/php/src/shown.rs", 200),
    ("bindings/php/src/socket/dial.rs", 300),
    ("bindings/php/src/socket/errors.rs", 200),
    ("bindings/php/src/socket/frames.rs", 350),
    ("bindings/php/src/socket/handshake.rs", 450),
    ("bindings/php/src/socket/mod.rs", 150),
    ("bindings/php/src/socket/received.rs", 200),
    ("bindings/php/src/sse/error.rs", 200),
    ("bindings/php/src/sse/mod.rs", 150),
    ("bindings/php/src/sse/parse.rs", 300),
    ("bindings/php/src/sse/reconnect.rs", 200),
    ("bindings/php/src/sse/write.rs", 150),
    ("bindings/php/src/statement.rs", 350),
    ("bindings/php/src/statement/format.rs", 200),
    ("bindings/php/src/steps.rs", 100),
    ("bindings/php/src/thrown.rs", 300),
    ("bindings/php/src/thrown/constructed.rs", 100),
    ("bindings/php/src/thrown/saying.rs", 250),
    ("bindings/php/src/thrown/unmade.rs", 100),
    ("bindings/php/src/time.rs", 200),
    ("bindings/php/src/token/code.rs", 300),
    ("bindings/php/src/token/error.rs", 300),
    ("bindings/php/src/token/hash.rs", 150),
    ("bindings/php/src/token/keys.rs", 250),
    ("bindings/php/src/token/mint.rs", 250),
    ("bindings/php/src/token/mod.rs", 150),
    ("bindings/php/src/token/read.rs", 300),
    ("bindings/php/src/token/totp.rs", 250),
    ("bindings/php/src/toml/error.rs", 300),
    ("bindings/php/src/toml/file.rs", 450),
    ("bindings/php/src/toml/limits.rs", 150),
    ("bindings/php/src/toml/mod.rs", 100),
    ("bindings/php/src/toml/value.rs", 400),
    ("bindings/php/src/trace/context.rs", 300),
    ("bindings/php/src/trace/errors.rs", 250),
    ("bindings/php/src/trace/export.rs", 500),
    ("bindings/php/src/trace/export/sending.rs", 200),
    ("bindings/php/src/trace/logger.rs", 250),
    ("bindings/php/src/trace/meter.rs", 350),
    ("bindings/php/src/trace/mod.rs", 550),
    ("bindings/php/src/trace/tracer.rs", 400),
    ("bindings/php/src/units/error.rs", 350),
    ("bindings/php/src/units/mod.rs", 200),
    ("bindings/php/src/units/size.rs", 450),
    ("bindings/php/src/units/time.rs", 250),
    ("bindings/php/src/unmet.rs", 250),
    ("bindings/php/src/version.rs", 200),
    ("bindings/php/src/webhook/bot_framework.rs", 150),
    ("bindings/php/src/webhook/endorsement.rs", 150),
    ("bindings/php/src/webhook/enums.rs", 450),
    ("bindings/php/src/webhook/mod.rs", 650),
    ("bindings/php/src/webhook/refused.rs", 250),
    // The schemes a caller makes hold texts of PHP's, which the crate's
    // borrow, and a bound is an int or a float: the crate takes each.
    ("bindings/php/src/webhook/scheme.rs", 300),
    ("bindings/php/src/webhook/seen.rs", 150),
    ("bindings/php/src/webhook/sign.rs", 250),
    ("bindings/php/src/webhook/unsigned.rs", 150),
    ("bindings/php/src/webhook/verified.rs", 300),
    ("bindings/php/src/webpush/answer.rs", 200),
    ("bindings/php/src/webpush/endpoint.rs", 200),
    ("bindings/php/src/webpush/error.rs", 250),
    ("bindings/php/src/webpush/message.rs", 300),
    ("bindings/php/src/webpush/mod.rs", 150),
    ("bindings/php/src/webpush/send.rs", 200),
    ("bindings/php/src/webpush/service.rs", 50),
    ("bindings/php/src/yaml/edit.rs", 300),
    ("bindings/php/src/yaml/error.rs", 300),
    ("bindings/php/src/yaml/mod.rs", 200),
    ("bindings/php/src/yaml/node.rs", 400),
    ("bindings/php/src/yaml/options.rs", 300),
    // A tree PHP holds owns its texts, which the crate's borrows.
    ("bindings/php/src/yaml/tree.rs", 200),
    ("bindings/php/src/zone.rs", 100),
    ("bindings/python/src/cassette.rs", 200),
    ("bindings/python/src/clock.rs", 100),
    ("bindings/python/src/cloudevents.rs", 100),
    ("bindings/python/src/doctor.rs", 150),
    ("bindings/python/src/egress.rs", 150),
    ("bindings/python/src/failure.rs", 100),
    ("bindings/python/src/failure/raising.rs", 150),
    ("bindings/python/src/failure/said.rs", 100),
    ("bindings/python/src/hls.rs", 150),
    ("bindings/python/src/http.rs", 100),
    ("bindings/python/src/lib.rs", 300),
    ("bindings/python/src/locale.rs", 300),
    ("bindings/python/src/messageformat.rs", 250),
    ("bindings/python/src/openid.rs", 150),
    ("bindings/python/src/problem.rs", 100),
    ("bindings/python/src/redact.rs", 400),
    ("bindings/python/src/redact/asked.rs", 150),
    ("bindings/python/src/schedule.rs", 150),
    ("bindings/python/src/secret.rs", 100),
    // Every feature that takes a secret reads one here, and a host it is
    // bound to beside it, so that a value read is wiped in one place.
    ("bindings/python/src/secrets.rs", 200),
    ("bindings/python/src/session.rs", 100),
    ("bindings/python/src/statement.rs", 150),
    ("bindings/python/src/task.rs", 150),
    ("bindings/python/src/token.rs", 200),
    ("bindings/python/src/trace.rs", 400),
    ("bindings/python/src/versions.rs", 100),
    ("bindings/python/src/webauthn.rs", 150),
    ("bindings/python/src/webhook.rs", 200),
    ("bindings/wasm/src/js.rs", 150),
    ("bindings/wasm/src/js/openid.rs", 150),
    ("bindings/wasm/src/js/redact.rs", 400),
    ("bindings/wasm/src/js/session.rs", 150),
    ("bindings/wasm/src/js/statement.rs", 100),
    ("bindings/wasm/src/js/token.rs", 150),
    ("bindings/wasm/src/js/webauthn.rs", 150),
    ("bindings/wasm/src/js/webhook.rs", 300),
    ("bindings/wit/src/bound.rs", 250),
    ("bindings/wit/src/carried.rs", 100),
    ("bindings/wit/src/cassette.rs", 250),
    ("bindings/wit/src/cloudevents.rs", 150),
    ("bindings/wit/src/crossing.rs", 350),
    ("bindings/wit/src/doctor.rs", 150),
    ("bindings/wit/src/egress.rs", 200),
    ("bindings/wit/src/hls.rs", 150),
    ("bindings/wit/src/http.rs", 150),
    ("bindings/wit/src/lib.rs", 200),
    ("bindings/wit/src/locale.rs", 300),
    ("bindings/wit/src/messageformat.rs", 450),
    ("bindings/wit/src/openid.rs", 200),
    ("bindings/wit/src/placed.rs", 100),
    ("bindings/wit/src/problem.rs", 150),
    ("bindings/wit/src/quiet.rs", 100),
    ("bindings/wit/src/redact.rs", 350),
    ("bindings/wit/src/said.rs", 150),
    ("bindings/wit/src/schedule.rs", 150),
    ("bindings/wit/src/secret.rs", 150),
    ("bindings/wit/src/session.rs", 100),
    ("bindings/wit/src/shapes.rs", 350),
    ("bindings/wit/src/statement.rs", 100),
    ("bindings/wit/src/token.rs", 200),
    ("bindings/wit/src/trace.rs", 450),
    ("bindings/wit/src/webauthn.rs", 200),
    ("bindings/wit/src/webhook.rs", 300),
];

/// The wasm module's glue, which the host's suite does not compile.
const WASM_GLUE: &str = "bindings/wasm/src/js.rs";

/// The directory of the wasm glue's modules, an engine's each.
const WASM_MODULES: &str = "bindings/wasm/src/js";

/// The directory every file of which is the PHP extension's glue.
const PHP_GLUE: &str = "bindings/php/src";

/// The directory every file of which is the Python extension's glue.
const PYTHON_GLUE: &str = "bindings/python/src";

/// The directory every file of which is the C ABI's glue.
const C_GLUE: &str = "bindings/c/src";

/// The directory every file of which is the WIT component's glue.
const WIT_GLUE: &str = "bindings/wit/src";

/// Every Rust file under `directory`, by its path from `root`.
pub(crate) fn rust_files(root: &Path, directory: &Path, into: &mut Vec<String>) {
    let entries = fs::read_dir(directory).expect("the glue's directory can be read");
    for entry in entries {
        let path: PathBuf = entry.expect("an entry can be read").path();
        if path.is_dir() {
            rust_files(root, &path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let label = path.strip_prefix(root).expect("below the root");
            into.push(label.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// What breaks the caps: a glue file past its cap, a glue file with none,
/// and a cap for a file that is gone, which would pass over the file that
/// comes back by its name.
fn broken(found: &[(String, usize)], caps: &[(&str, usize)]) -> Vec<String> {
    let mut broken = Vec::new();
    for (file, lines) in found {
        match caps.iter().find(|(capped, _)| capped == file) {
            Some((_, cap)) if lines > cap => broken.push(format!(
                "{file} has {lines} lines; its cap is {cap}: move what it decides into bindings/bridge"
            )),
            Some(_) => {}
            None => broken.push(format!(
                "{file} is glue with no cap; give it a row in {}",
                file!()
            )),
        }
    }
    for (capped, _) in caps {
        if !found.iter().any(|(file, _)| file == capped) {
            broken.push(format!(
                "{capped} has a cap and is gone; take its row out of {}",
                file!()
            ));
        }
    }
    broken
}

/// Q6.1: every glue file is within its cap, and has one.
#[test]
fn every_glue_file_is_within_its_cap() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace's root exists");
    let mut files = vec![WASM_GLUE.to_owned()];
    rust_files(&root, &root.join(WASM_MODULES), &mut files);
    rust_files(&root, &root.join(PHP_GLUE), &mut files);
    rust_files(&root, &root.join(PYTHON_GLUE), &mut files);
    rust_files(&root, &root.join(C_GLUE), &mut files);
    rust_files(&root, &root.join(WIT_GLUE), &mut files);
    let found: Vec<(String, usize)> = files
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(root.join(&file)).expect("a glue file can be read");
            (file, text.lines().count())
        })
        .collect();
    assert!(found.len() > 2, "the PHP extension's glue is found");
    held("the glue is not kept thin", &broken(&found, CAPS));
}

#[test]
fn a_file_past_its_cap_a_file_with_none_and_a_cap_with_no_file_are_named() {
    let found = vec![
        ("bindings/php/src/thin.rs".to_owned(), 100),
        ("bindings/php/src/grown.rs".to_owned(), 101),
        ("bindings/php/src/new.rs".to_owned(), 1),
    ];
    let caps = [
        ("bindings/php/src/thin.rs", 100),
        ("bindings/php/src/grown.rs", 100),
        ("bindings/php/src/gone.rs", 100),
    ];
    assert_eq!(
        broken(&found, &caps),
        [
            "bindings/php/src/grown.rs has 101 lines; its cap is 100: move what it decides into bindings/bridge".to_owned(),
            format!("bindings/php/src/new.rs is glue with no cap; give it a row in {}", file!()),
            format!("bindings/php/src/gone.rs has a cap and is gone; take its row out of {}", file!()),
        ]
    );
}

/// The aliases an extension's glue does not name: the glue's directory, the
/// alias, and how a result is spelt there.
const ALIASES: [(&str, &str, &str); 2] = [
    (PHP_GLUE, "PhpResult", "Result<T, PhpException>"),
    (PYTHON_GLUE, "PyResult", "crate::failure::Result<T>"),
];

/// Every line of `found`, files and their text, that names `alias` as a word
/// of its own, by its file and line, and `spelt`, what it is to be.
fn aliased(found: &[(String, String)], alias: &str, spelt: &str) -> Vec<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut aliased = Vec::new();
    for (file, text) in found {
        for (at, line) in (1..).zip(text.lines()) {
            let named = line.match_indices(alias).any(|(start, _)| {
                let before = line.get(..start).and_then(|text| text.chars().next_back());
                let after = line
                    .get(start + alias.len()..)
                    .and_then(|text| text.chars().next());
                !before.is_some_and(word) && !after.is_some_and(word)
            });
            if named {
                aliased.push(format!(
                    "{file}:{at}: spell {alias}<T> as {spelt}, which cargo-mutants reads as a result"
                ));
            }
        }
    }
    aliased
}

/// Every file of the glue under `directory`, and its text.
fn glue(directory: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace's root exists");
    let mut files = Vec::new();
    rust_files(&root, &root.join(directory), &mut files);
    files
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(root.join(&file)).expect("a glue file can be read");
            (file, text)
        })
        .collect()
}

/// Every result of an extension's glue is named as one, so cargo-mutants
/// makes the `Ok(…)` mutants of each call that may fail.
#[test]
fn an_extension_s_glue_names_every_result_as_one() {
    for (directory, alias, spelt) in ALIASES {
        let found = glue(directory);
        assert!(found.len() > 2, "the glue under {directory} is found");
        held(
            &format!("{directory} names a result by {alias}"),
            &aliased(&found, alias, spelt),
        );
    }
}

#[test]
fn the_alias_is_named_where_it_is_a_word_of_its_own() {
    let found = vec![
        (
            "bindings/php/src/used.rs".to_owned(),
            "use ext_php_rs::exception::PhpResult;\nfn f() -> Result<(), PhpException> {}\n"
                .to_owned(),
        ),
        (
            "bindings/php/src/returned.rs".to_owned(),
            "struct PhpResults;\nfn g() -> MyPhpResult {}\nfn h() -> PhpResult<u8> {}\n".to_owned(),
        ),
    ];
    let advice =
        "spell PhpResult<T> as Result<T, PhpException>, which cargo-mutants reads as a result";
    assert_eq!(
        aliased(&found, "PhpResult", "Result<T, PhpException>"),
        [
            format!("bindings/php/src/used.rs:1: {advice}"),
            format!("bindings/php/src/returned.rs:3: {advice}"),
        ]
    );
    let python = vec![(
        "bindings/python/src/asked.rs".to_owned(),
        "use crate::failure::Result;\nfn f() -> Result<()> {}\nfn g() -> PyResult<()> {}\n"
            .to_owned(),
    )];
    assert_eq!(
        aliased(&python, "PyResult", "crate::failure::Result<T>"),
        [
            "bindings/python/src/asked.rs:3: spell PyResult<T> as crate::failure::Result<T>, which cargo-mutants reads as a result"
        ]
    );
}

/// The one file of the extension's glue that calls PHP's code, catching a
/// fatal error of PHP's where it does.
const CALLING: &str = "bindings/php/src/calling.rs";

/// What calls PHP's code, as ext-php-rs names it: a class asked for by its
/// name, or named by a callable, is one an autoloader may load. So is what an
/// `Iterable` walks, and the iterator ext-php-rs asks it for is let go of by
/// nobody: `php::walked` has PHP walk it.
const CALLS: [&str; 9] = [
    ".try_call",
    "::try_call",
    "::try_find(",
    "ZendCallable",
    ".is_callable(",
    "_call_user_function_impl",
    "zend_call_known_function",
    "Iterable",
    ".traversable(",
];

/// Every line of `found`, files and their text, that calls PHP's code by
/// one of [`CALLS`] outside [`CALLING`], by its file and line.
fn unguarded(found: &[(String, String)]) -> Vec<String> {
    let mut unguarded = Vec::new();
    for (file, text) in found.iter().filter(|(file, _)| file != CALLING) {
        for (at, line) in (1..).zip(text.lines()) {
            if CALLS.iter().any(|call| line.contains(call)) {
                unguarded.push(format!(
                    "{file}:{at}: call PHP through `crate::calling`, as a fatal error jumps past this one and leaves what the frames hold"
                ));
            }
        }
    }
    unguarded
}

/// The extension calls PHP's code through `calling` alone, where a fatal
/// error is caught and what the extension holds is dropped.
#[test]
fn the_php_glue_calls_php_where_a_fatal_error_is_caught() {
    let found = glue(PHP_GLUE);
    assert!(
        found.iter().any(|(file, _)| file == CALLING),
        "the file that calls PHP is found"
    );
    held("the PHP glue calls PHP unguarded", &unguarded(&found));
}

#[test]
fn a_call_outside_the_guard_is_named_by_its_line() {
    let found =
        vec![
        (CALLING.to_owned(), "callable.try_call(arguments)\n".to_owned()),
        (
            "bindings/php/src/called.rs".to_owned(),
            "let a = 1;\nobject.try_call_method(\"now\", vec![])\nClassEntry::try_find(\"A\")\n"
                .to_owned(),
        ),
        (
            "bindings/php/src/asked.rs".to_owned(),
            "ZendCallable::new(value)\nvalue.is_callable()\nknown: Iterable,\nvalue.traversable()\ncalling::callable(value)\n"
                .to_owned(),
        ),
        (
            "bindings/php/src/passed.rs".to_owned(),
            "call.and_then(ZendCallable::try_call)\ncalling::call(&callable, vec![])\n".to_owned(),
        ),
    ];
    let advice = "call PHP through `crate::calling`, as a fatal error jumps past this one and leaves what the frames hold";
    assert_eq!(
        unguarded(&found),
        [
            format!("bindings/php/src/called.rs:2: {advice}"),
            format!("bindings/php/src/called.rs:3: {advice}"),
            format!("bindings/php/src/asked.rs:1: {advice}"),
            format!("bindings/php/src/asked.rs:2: {advice}"),
            format!("bindings/php/src/asked.rs:3: {advice}"),
            format!("bindings/php/src/asked.rs:4: {advice}"),
            format!("bindings/php/src/passed.rs:1: {advice}"),
        ]
    );
}

/// What has PHP run code of the application's, as the glue names it: what
/// goes through [`CALLING`], itself or by a helper of the extension's.
const RUNS: [&str; 12] = [
    "calling::",
    "failure::call(",
    "failure::new(",
    "php::text(",
    "php::walked(",
    "time::given(",
    "time::told(",
    "time::instant(",
    "time::date(",
    "Asked::of(",
    ".ask(",
    "pairs_of(",
];

/// Every line of `found`, files and their text, that reads an array where it
/// is, in a file that has PHP run code by one of [`RUNS`], outside
/// [`CALLING`], by its file and line. A file is asked as a whole, as what
/// runs PHP's code is often a function beside the one that walks.
fn unheld(found: &[(String, String)]) -> Vec<String> {
    let mut unheld = Vec::new();
    let running = found
        .iter()
        .filter(|(file, text)| file != CALLING && RUNS.iter().any(|run| text.contains(run)));
    for (file, text) in running {
        for (at, line) in (1..).zip(text.lines()) {
            if line.contains(".array()") {
                unheld.push(format!(
                    "{file}:{at}: read the array through `calling::array`, which holds it, as the code PHP runs may let go of it meanwhile"
                ));
            }
        }
    }
    unheld
}

/// The extension holds each array it reads in a file that has PHP run code
/// of the application's.
#[test]
fn the_php_glue_holds_an_array_while_php_may_let_go_of_it() {
    held(
        "the PHP glue reads an array it does not hold",
        &unheld(&glue(PHP_GLUE)),
    );
}

#[test]
fn an_array_read_unheld_beside_a_call_is_named_by_its_line() {
    let mut found = vec![
        (
            CALLING.to_owned(),
            "calling::call()\nheld.array()\n".to_owned(),
        ),
        (
            "bindings/php/src/pure.rs".to_owned(),
            "value.array()\n".to_owned(),
        ),
        (
            "bindings/php/src/held.rs".to_owned(),
            "calling::array(value, read)\n".to_owned(),
        ),
    ];
    assert_eq!(unheld(&found), [""; 0]);
    for run in RUNS {
        found.push((format!("{run}.rs"), format!("value.array()\n{run}\n")));
    }
    let advice = "read the array through `calling::array`, which holds it, as the code PHP runs may let go of it meanwhile";
    assert_eq!(
        unheld(&found),
        RUNS.map(|run| format!("{run}.rs:1: {advice}"))
    );
}

/// cargo-mutants builds a mutant for the host, where the wasm glue is not
/// compiled, so a mutant of it would pass unnoticed: `js.rs` and every
/// module under `js/` are named in the list of glue mutated for its target,
/// whose mutants the vectors through every engine's module test.
#[test]
fn the_wasm_glue_is_mutated_for_its_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace's root exists");
    let listed = fs::read_to_string(root.join(".cargo/mutants-wasm.toml"))
        .expect("the list of glue mutated for its target can be read");
    let mut files = vec![WASM_GLUE.to_owned()];
    rust_files(&root, &root.join(WASM_MODULES), &mut files);
    for file in files {
        assert!(
            listed.contains(&format!("\"{file}\",")),
            "{file} is not in {listed}"
        );
    }
    assert!(
        listed.contains("package = \"lunarlight-wasm\"\ntests = \"vectors\"\n"),
        "the glue's mutants are tested by its vectors"
    );
}
