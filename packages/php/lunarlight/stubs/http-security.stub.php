<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: what a server writes beside a body, the security headers of an
// answer, the fields of its limits and a route's retirement. The stubs of `http` are a file for each
// part of it, `http-<part>.stub.php`. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * What a directive of a policy says the sources of. Who may frame a page, `frame-ancestors`,
     * `SecurityHeaders` writes from its own choice in place of the policy's, where that choice is
     * made.
     */
    enum CspDirective: string
    {
        /** Each kind of thing loaded that no other directive names. */
        case DefaultSrc = 'default-src';

        /** Scripts, inline ones among them. */
        case ScriptSrc = 'script-src';

        /** Styles, inline ones among them. */
        case StyleSrc = 'style-src';

        /** Images. */
        case ImgSrc = 'img-src';

        /** Fonts. */
        case FontSrc = 'font-src';

        /** What a script may send a request or open a connection to. */
        case ConnectSrc = 'connect-src';

        /** Sound and film. */
        case MediaSrc = 'media-src';

        /** Plugins. */
        case ObjectSrc = 'object-src';

        /** Pages framed in this one. */
        case FrameSrc = 'frame-src';

        /** Workers. */
        case WorkerSrc = 'worker-src';

        /** An application's manifest. */
        case ManifestSrc = 'manifest-src';

        /** What a `<base>` may name. */
        case BaseUri = 'base-uri';

        /** Where a form may be sent. */
        case FormAction = 'form-action';

        /** The pages that may frame this one. */
        case FrameAncestors = 'frame-ancestors';
    }

    /** Where something a directive names may come from. Only the extension makes one. */
    final class CspSource
    {
        private function __construct()
        {
        }

        /** The page's own origin. */
        public static function ownOrigin(): CspSource
        {
        }

        /** Any host, over TLS. */
        public static function https(): CspSource
        {
        }

        /** What a `data:` URL holds in itself. */
        public static function data(): CspSource
        {
        }

        /** What the page made, by a `blob:` URL. */
        public static function blob(): CspSource
        {
        }

        /**
         * `host`, at `port`, or at its scheme's where that is left out.
         *
         * @throws ValueError where `port` is no port
         */
        public static function host(HostName $host, ?int $port = null): CspSource
        {
        }

        /** Every host under `host`, and not `host` itself. */
        public static function under(HostName $host): CspSource
        {
        }

        /** Whatever carries the answer's nonce, left out of an answer that has none. */
        public static function nonce(): CspSource
        {
        }

        /**
         * The inline script or style whose text has the SHA-256 `digest`, as
         * `hash('sha256', $text, true)` answers it.
         *
         * @throws ValueError where `digest` is not 32 bytes
         */
        public static function sha256(string $digest): CspSource
        {
        }

        /**
         * The same, by its SHA-384 `digest`, as `hash('sha384', $text, true)` answers it.
         *
         * @throws ValueError where `digest` is not 48 bytes
         */
        public static function sha384(string $digest): CspSource
        {
        }

        /**
         * The same, by its SHA-512 `digest`, as `hash('sha512', $text, true)` answers it.
         *
         * @throws ValueError where `digest` is not 64 bytes
         */
        public static function sha512(string $digest): CspSource
        {
        }

        /** What a script that was let in loads itself. */
        public static function strictDynamic(): CspSource
        {
        }

        /** WebAssembly compiled by a script. */
        public static function wasmUnsafeEval(): CspSource
        {
        }

        /** Any inline script or style, whoever put it in the page. */
        public static function unsafeInline(): CspSource
        {
        }

        /** A text run as a script. */
        public static function unsafeEval(): CspSource
        {
        }
    }

    /**
     * A nonce, a number used once, which marks the scripts and the styles the writer of a page put
     * in it. An answer that carries one is never kept. A dump shows its redaction. Only the
     * extension makes one.
     */
    final class Nonce
    {
        private function __construct()
        {
        }

        /**
         * The nonce of sixteen drawn bytes, such as `random_bytes(16)` draws, drawn anew for each
         * answer.
         *
         * @throws ValueError where `bytes` is not sixteen bytes
         */
        public static function fromRandom(#[SensitiveParameter] string $bytes): Nonce
        {
        }

        /** The nonce as the page writes it, which an attribute holds as it is. */
        public function expose(): string
        {
        }

        /**
         * What a dump shows of it: its redaction.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A Content-Security-Policy: each directive once, with its sources, in the order they were
     * first set. Each change answers a new policy. Only the extension makes one.
     */
    final class Csp
    {
        private function __construct()
        {
        }

        /** A policy with no directive, which holds a page to nothing. */
        public static function none(): Csp
        {
        }

        /**
         * The policy of a page that loads what is its own: everything from its own origin, a script
         * and a style inline only with the answer's nonce, no plugin, no `<base>`, and its forms
         * sent to its own origin.
         */
        public static function strict(): Csp
        {
        }

        /**
         * The same, `directive` letting in `sources` and nothing else: nothing at all where there
         * are none.
         *
         * @param array<array-key, CspSource> $sources
         *
         * @throws TypeError where a member of `sources` is no `CspSource`
         */
        public function set(CspDirective $directive, array $sources): Csp
        {
        }

        /** The same, without `directive`. */
        public function without(CspDirective $directive): Csp
        {
        }

        /**
         * The same, a page asking for what it names over plain HTTP over TLS instead, as
         * `upgrade-insecure-requests` says.
         */
        public function upgradingInsecureRequests(): Csp
        {
        }

        /**
         * The same, a script handing the DOM no text where it would run as HTML or as a script but
         * through a Trusted Types policy, as `require-trusted-types-for 'script'` says.
         */
        public function requiringTrustedTypes(): Csp
        {
        }

        /**
         * The same, a page making the Trusted Types policies of `names` alone, as `trusted-types`
         * says: none at all where there are none.
         *
         * @param array<array-key, string> $names
         *
         * @throws TypeError where a member of `names` is no string
         * @throws ValueError where one is empty or holds a character other than letters, digits,
         *                    `-`, `#`, `=`, `_`, `/`, `@`, `.` and `%`
         */
        public function trustedTypes(array $names): Csp
        {
        }

        /**
         * The same, a browser reporting what the policy refused to the group `group`, which
         * `SecurityHeaders::reportingTo()` names the address of.
         *
         * @throws ValueError where `group` is no key of a structured field: a lower-case letter or
         *                    `*`, then lower-case letters, digits, `_`, `-`, `.` and `*`
         */
        public function reportTo(string $group): Csp
        {
        }

        /**
         * The policy as its header's value, with `nonce` where the answer has one: empty where the
         * policy says nothing.
         */
        public function write(?Nonce $nonce = null): string
        {
        }
    }

    /** A part of the security headers, by which it is left out. */
    enum SecurityPart: string
    {
        /** `Content-Security-Policy`, but for who may frame a page. */
        case Csp = 'csp';

        /** `Strict-Transport-Security`. */
        case Hsts = 'hsts';

        /** `X-Content-Type-Options: nosniff`. */
        case Nosniff = 'nosniff';

        /** `Referrer-Policy`. */
        case Referrer = 'referrer';

        /** Who may frame a page. */
        case Framing = 'framing';

        /** `Cross-Origin-Opener-Policy`. */
        case Opener = 'opener';

        /** `Cross-Origin-Resource-Policy`. */
        case Resource = 'resource';

        /** `Permissions-Policy`. */
        case Permissions = 'permissions';

        /** `Reporting-Endpoints`. */
        case Reporting = 'reporting';
    }

    /**
     * Whether a page keeps a hold on a page of another origin it opens, or that opens it, as
     * `Cross-Origin-Opener-Policy` says.
     */
    enum OpenerPolicy: string
    {
        /** No hold either way on a page of another origin. */
        case SameOrigin = 'same-origin';

        /**
         * None but on the pages it opens itself, which keep theirs: a sign-in of another site in a
         * window it opens.
         */
        case SameOriginAllowPopups = 'same-origin-allow-popups';

        /** None on what opens it, even of its own origin, while the pages it opens keep theirs. */
        case NoopenerAllowPopups = 'noopener-allow-popups';

        /** Any hold, as a browser keeps where nothing is said. */
        case UnsafeNone = 'unsafe-none';
    }

    /**
     * Which pages may load an answer where they did not ask with CORS, as
     * `Cross-Origin-Resource-Policy` says.
     */
    enum ResourcePolicy: string
    {
        /** Pages of its own origin alone. */
        case SameOrigin = 'same-origin';

        /** Pages of its own site. */
        case SameSite = 'same-site';

        /** Any page. */
        case CrossOrigin = 'cross-origin';
    }

    /** What a page tells the site a link or a request of it goes to of its own address. */
    enum Referrer: string
    {
        /**
         * Nothing, not to its own origin either. A form of such a page that posts, to its own
         * origin too, is sent with `Origin: null` (Fetch, "append a request `Origin` header",
         * <https://fetch.spec.whatwg.org/#append-a-request-origin-header>), which a service that
         * holds an `Origin` to its own refuses. `SameOrigin` tells another site as little and
         * leaves the `Origin` whole.
         */
        case NoReferrer = 'no-referrer';

        /** The whole address to its own origin, and nothing to another. */
        case SameOrigin = 'same-origin';

        /** The origin alone, and nothing from a page over TLS to one that is not. */
        case StrictOrigin = 'strict-origin';

        /**
         * The whole address to its own origin and the origin alone to another, and nothing from a
         * page over TLS to one that is not.
         */
        case StrictOriginWhenCrossOrigin = 'strict-origin-when-cross-origin';
    }

    /**
     * The security headers of an answer, each part of them on until it is left out by its name.
     * Each change answers a new set. Only the extension makes one.
     */
    final class SecurityHeaders
    {
        /** How long a browser asks for a site over TLS alone unless told another, in seconds. */
        public const int HSTS_SECONDS = 31_536_000;

        private function __construct()
        {
        }

        /**
         * Every part, as strict as a page that is all its own can be held: `Csp::strict()`, a year
         * of TLS alone for this host, `nosniff`, `Referrer::SameOrigin`, which tells another
         * site nothing and leaves a page's own forms their `Origin`, and no framing. The opener
         * and resource policies, the features a page uses and where it reports are the caller's to
         * say.
         */
        public static function strict(): SecurityHeaders
        {
        }

        /**
         * The same, a page held to `policy`. Its `frame-ancestors`, where it has one, is written
         * where who may frame a page is left out, and stands aside for that choice where it is
         * made.
         */
        public function csp(Csp $policy): SecurityHeaders
        {
        }

        /**
         * The same, a browser asking for this host over TLS alone for `seconds` from each answer: 0
         * takes back what it was told before.
         *
         * @throws ValueError where `seconds` is below zero
         */
        public function hsts(int $seconds): SecurityHeaders
        {
        }

        /**
         * As `hsts()`, for this host and every host under it.
         *
         * @throws ValueError where `seconds` is below zero
         */
        public function hstsWithSubdomains(int $seconds): SecurityHeaders
        {
        }

        /** The same, a page telling others of its address what `policy` says. */
        public function referrer(Referrer $policy): SecurityHeaders
        {
        }

        /** The same, a page framed by no page. */
        public function framedByNobody(): SecurityHeaders
        {
        }

        /** The same, a page framed by pages of its own origin alone. */
        public function framedByOwnPages(): SecurityHeaders
        {
        }

        /**
         * The same, a page framed by pages of `hosts` alone.
         *
         * @param array<array-key, HostName> $hosts
         *
         * @throws TypeError where a member of `hosts` is no `HostName`
         */
        public function framedBy(array $hosts): SecurityHeaders
        {
        }

        /** The same, a page keeping a hold on pages of other origins as `policy` says. */
        public function opener(OpenerPolicy $policy): SecurityHeaders
        {
        }

        /** The same, the answer loaded by the pages `policy` says. */
        public function resource(ResourcePolicy $policy): SecurityHeaders
        {
        }

        /**
         * The same, `feature`, such as `camera`, used by no page, this one or one it frames.
         *
         * @throws ValueError where `feature` is no key of a structured field: a lower-case letter
         *                    or `*`, then lower-case letters, digits, `_`, `-`, `.` and `*`
         */
        public function allowingNobody(string $feature): SecurityHeaders
        {
        }

        /**
         * The same, `feature` used by this page and the pages of its own origin it frames, and by
         * the pages of `hosts`, over TLS, it frames that are let use it too.
         *
         * @param array<array-key, HostName>|null $hosts
         *
         * @throws ValueError as `allowingNobody()`
         * @throws TypeError where a member of `hosts` is no `HostName`
         */
        public function allowingOwnOrigin(string $feature, ?array $hosts = null): SecurityHeaders
        {
        }

        /**
         * The same, `feature` used by this page and any page it frames that is let use it too.
         *
         * @throws ValueError as `allowingNobody()`
         */
        public function allowingAnyone(string $feature): SecurityHeaders
        {
        }

        /**
         * The same, a browser reporting to `endpoint` what is sent to the group `group`, such as
         * what a policy that says `Csp::reportTo()` of it refused, in place of the endpoint it had.
         * A browser sends no report to an endpoint over plain HTTP but to this machine.
         *
         * @throws ValueError where `group` is no key of a structured field
         */
        public function reportingTo(string $group, Base $endpoint): SecurityHeaders
        {
        }

        /** The same, without `part`. */
        public function without(SecurityPart $part): SecurityHeaders
        {
        }

        /**
         * Each header, its name in lower case and its value, in one order: `nonce` in the policy
         * where the answer has one, and `Strict-Transport-Security` where the client's connection
         * is `encrypted`.
         *
         * @return list<array{string, string}>
         */
        public function write(bool $encrypted, ?Nonce $nonce = null): array
        {
        }
    }

    /**
     * A limit, by its name: what it allows or what is left of it, and its window where it has one;
     * and the fields of the IETF draft that `Quota::DRAFT` names, which say them.
     */
    final class Quota
    {
        /** The version of the draft the fields are written by. */
        public const string DRAFT = 'draft-ietf-httpapi-ratelimit-headers-12';

        /** The field that says what is left of a limit. */
        public const string LIMIT = 'ratelimit';

        /** The field that says what each limit allows. */
        public const string POLICY = 'ratelimit-policy';

        /**
         * The limit `name`, of `count` requests, in a window of `milliseconds` where it has one.
         *
         * @throws ValueError where either number is below zero
         */
        public function __construct(string $name, int $count, ?int $milliseconds = null)
        {
        }

        /**
         * The value of `RateLimit-Policy` that says what each of `quotas` allows, or `null` where
         * there is none or one cannot be written: a name that is not printable ASCII, or a number
         * past 15 digits. Of two of one name, whatever its case, the first is written.
         *
         * @param array<array-key, Quota> $quotas
         *
         * @throws TypeError where a member of `quotas` is no `Quota`
         */
        public static function policies(array $quotas): ?string
        {
        }

        /**
         * The value of `RateLimit` that says what is left of each of `quotas`, as `policies()`
         * writes its own.
         *
         * @param array<array-key, Quota> $quotas
         *
         * @throws TypeError where a member of `quotas` is no `Quota`
         */
        public static function standings(array $quotas): ?string
        {
        }
    }

    /** Why a route's retirement cannot be said. */
    enum RetirementFault: string
    {
        /** A moment is no RFC 3339 timestamp from 1970 on. */
        case Moment = 'moment';

        /** The route goes before it is deprecated. */
        case Order = 'order';

        /** A link's target is empty, or holds a character no target does. */
        case Target = 'target';
    }

    /** A route's retirement that cannot be said: why. */
    final class RetirementError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly RetirementFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): RetirementFault
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * A route that is going: since when it is deprecated, when it goes, what follows it, and where
     * the change is explained. Each change answers a new one. Only the extension makes one.
     */
    final class Retirement
    {
        private function __construct()
        {
        }

        /**
         * Deprecated since `since`, which may be to come, and gone at `sunset` where that is
         * decided, each an RFC 3339 timestamp and kept to its second.
         *
         * @throws RetirementError of `moment` or `order`
         */
        public static function read(string $since, ?string $sunset = null): Retirement
        {
        }

        /**
         * The same, followed by what is at `target`, a URL or a path.
         *
         * @throws RetirementError of `target`
         */
        public function followedBy(string $target): Retirement
        {
        }

        /**
         * The same, explained to a person at `target`, a URL or a path.
         *
         * @throws RetirementError of `target`
         */
        public function explainedAt(string $target): Retirement
        {
        }

        /**
         * Each header, its name in lower case and its value, in one order.
         *
         * @return list<array{string, string}>
         */
        public function write(): array
        {
        }
    }
}
