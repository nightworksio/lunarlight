<?php

// The classes ext-lunarlight registers for `webhook`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Webhook\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method, and a dump shows its
// redaction. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Webhook {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use Throwable;
    use TypeError;
    use ValueError;

    /** The vendors of the catalogue, each by the name the engine gives it. */
    enum Vendor: string
    {
        case BookingExperts = 'booking_experts';
        case Calendly = 'calendly';
        case Discord = 'discord';
        case ForgejoGitea = 'forgejo_gitea';
        case GitHub = 'github';
        case GitLab = 'gitlab';
        case GitLabToken = 'gitlab_token';
        case GoogleAds = 'google_ads';
        case HubSpot = 'hubspot';
        case Leat = 'leat';
        case LinkedIn = 'linkedin';
        case Mailchimp = 'mailchimp';
        case MatrixAppservice = 'matrix_appservice';
        case Meta = 'meta';
        case Mollie = 'mollie';
        case Pipedrive = 'pipedrive';
        case PlugAndPay = 'plug_and_pay';
        case Resos = 'resos';
        case Shopify = 'shopify';
        case Slack = 'slack';
        case StandardWebhooks = 'standard_webhooks';
        case StandardWebhooksAsymmetric = 'standard_webhooks_asymmetric';
        case Stripe = 'stripe';
        case Tally = 'tally';
        case Trengo = 'trengo';
        case Twilio = 'twilio';
        case Typeform = 'typeform';
        case WebinarGeek = 'webinargeek';
        case Weeztix = 'weeztix';
        case WooCommerce = 'woocommerce';
        case Zapier = 'zapier';

        /** How the vendor proves that a delivery is its own. */
        public function scheme(): Scheme
        {
        }
    }

    enum Hash: string
    {
        case Sha1 = 'sha1';
        case Sha256 = 'sha256';
    }

    enum Encoding: string
    {
        case Text = 'text';
        case Hex = 'hex';
        case Base64 = 'base64';
    }

    enum Proof: string
    {
        case Signed = 'signed';
        case Presented = 'presented';
    }

    /** Which time of a delivery or a token is not accepted. */
    enum Timing: string
    {
        case Expired = 'expired';
        case NotYet = 'not_yet';
        case IssuedAhead = 'issued_ahead';
        case Backward = 'backward';
        case TooLong = 'too_long';
        case NoExpiry = 'no_expiry';
        case NoIssue = 'no_issue';
        case NotWhole = 'not_whole';

        /** What a refusal says of the time, in the engine's words. */
        public function says(): string
        {
        }
    }

    /** Why a delivery or a token is refused. */
    enum Reason: string
    {
        case Missing = 'missing';
        case Repeated = 'repeated';
        case Malformed = 'malformed';
        case WrongSignature = 'wrong_signature';
        case OutsideTolerance = 'outside_tolerance';
        case Replayed = 'replayed';
        case Unidentified = 'unidentified';
        case Unkept = 'unkept';
        case NoKey = 'no_key';
        case UnusableKey = 'unusable_key';
        case UnknownKey = 'unknown_key';
        case Unaddressed = 'unaddressed';
        case Algorithm = 'algorithm';
        case Critical = 'critical';
        case UnfitKey = 'unfit_key';
        case WrongIssuer = 'wrong_issuer';
        case WrongAudience = 'wrong_audience';
        case WrongAccount = 'wrong_account';
        case WrongNonce = 'wrong_nonce';
        case StaleSignIn = 'stale_sign_in';
        case WrongClaim = 'wrong_claim';

        /** What a refusal of the reason says, about `$what`, in the engine's words. */
        public function message(string $what, ?Timing $timing = null): string
        {
        }
    }

    /** Why a delivery is refused. Answer every one the same way, and keep the reason for your own log. */
    final class Refused extends RuntimeException implements Explain, Refusal
    {
        public readonly Reason $reason;

        /** The header or the claim, or what a store said, withheld. */
        public readonly ?string $what;

        public readonly ?Timing $timing;

        public function __construct(
            Reason $reason,
            ?string $what = null,
            ?Timing $timing = null,
            #[SensitiveParameter]
            ?Throwable $previous = null,
        ) {
        }

        /** The refusal of a delivery whose store threw `$failed`, which it keeps withheld. */
        public static function unkept(#[SensitiveParameter] Throwable $failed): self
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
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

    /** Where the deliveries that were accepted are remembered: only the application knows what its processes share. */
    interface Seen
    {
        /** Remembers `$id` up to and including `$until`, and answers whether it was new, in one step. */
        public function insert(#[SensitiveParameter] string $id, DateTimeImmutable $until): bool;

        /** Forgets `$id`, one it does not hold included, so the sender's next attempt is new. */
        public function release(#[SensitiveParameter] string $id): void;
    }

    final class Key
    {
        public readonly ?string $id;

        public function __construct(#[SensitiveParameter] string $secret, #[SensitiveParameter] ?string $id = null)
        {
        }

        public function expose(): string
        {
        }

        /** @return array{id: ?string, secret: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class Sent
    {
        public readonly string $method;

        public function __construct(#[SensitiveParameter] string $method, #[SensitiveParameter] string $url)
        {
        }

        public function expose(): string
        {
        }

        /** @return array{method: string, url: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class Scheme
    {
        /** The most seconds a caller may let a signed time be from now, to either side: twenty minutes. */
        public const int MOST_TOLERANCE = 1200;

        /** The most signatures of one delivery that are tried, and the most a caller may let one carry. */
        public const int MOST_SIGNATURES = 16;

        public readonly string $name;

        public static function vendor(Vendor|string $vendor): self
        {
        }

        public static function body(
            string $header,
            string $prefix = '',
            Hash|string|null $hash = null,
            Encoding|string|null $encoding = null,
        ): self {
        }

        public static function stamped(string $header, string $label = 'v1'): self
        {
        }

        public static function token(string $header): self
        {
        }

        /**
         * The same scheme, with a signed time accepted as far as `$seconds` from now to either side, in
         * place of the vendor's own: taken whole, its fraction dropped, from none to `MOST_TOLERANCE`,
         * one outside, however far, taken as the nearer end.
         *
         * @throws TypeError where `$seconds` is not finite
         */
        public function withTolerance(int|float $seconds): self
        {
        }

        /**
         * The same scheme, refusing a delivery that carries more than `$most` signatures of its version
         * as `malformed`, before any is checked: taken whole, its fraction dropped, from one to
         * `MOST_SIGNATURES`, one outside, however far, taken as the nearer end. Without it, the first
         * `MOST_SIGNATURES` are tried and the rest passed over.
         *
         * @throws TypeError where `$most` is not finite
         */
        public function withMostSignatures(int|float $most): self
        {
        }
    }

    final class Verifier
    {
        public function __construct(
            Vendor|Scheme|string $vendor,
            #[SensitiveParameter]
            Key|string ...$keys,
        ) {
        }

        /**
         * What was proven of a delivery, at the time `$clock` tells: PHP's own, where it is left out.
         *
         * @param array<array<?string>|string|null> $headers
         *
         * @throws Refused
         */
        public function verify(
            #[SensitiveParameter]
            array $headers,
            #[SensitiveParameter]
            string $body,
            ?Sent $sent = null,
            \Lunarlight\Clock\Clock|\Psr\Clock\ClockInterface|null $clock = null,
        ): Verified {
        }

        /** @return array{scheme: string, keys: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class Verified
    {
        /** A vendor's of the catalogue, the header of a scheme made here, or `openid` for a token. */
        public readonly string $scheme;

        public readonly Proof $proof;

        public readonly ?string $id;

        public readonly ?DateTimeImmutable $until;

        /** The id of the key that held, or null where it has none. */
        public readonly ?string $key;

        /** The SHA-256 of the body it was checked with, in lower-case hex, or null for a token. */
        public readonly ?string $digest;

        /** @throws Refused */
        public function once(Seen $seen, DateTimeInterface $until): self
        {
        }

        /**
         * Forgets the delivery in `$seen`, which `once` remembered, so its sender's next attempt is
         * accepted: for one whose handling failed. One that names no id asks `$seen` nothing.
         *
         * @throws Refused of `unkept` where the store threw
         */
        public function release(Seen $seen): void
        {
        }
    }

    final class OpenId
    {
        /** @param list<string> $issuers */
        public function __construct(array $issuers, string $audience, #[SensitiveParameter] string $email)
        {
        }

        public static function google(string $audience, #[SensitiveParameter] string $email): self
        {
        }

        /**
         * That the token a delivery carries is the expected one, at the time `$clock` tells: PHP's own, where it
         * is left out.
         *
         * @param array<array<?string>|string|null> $headers
         *
         * @throws Refused
         */
        public function verify(
            #[SensitiveParameter]
            array $headers,
            Jwks $keys,
            \Lunarlight\Clock\Clock|\Psr\Clock\ClockInterface|null $clock = null,
        ): Verified {
        }

        /** @return array{audience: string, email: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class Jwks
    {
        /** @throws Refused */
        public static function read(#[SensitiveParameter] string $json): self
        {
        }

        /** The text the keys were read from. */
        public function exposeJson(): string
        {
        }

        /** @return array{json: string, ids: list<string>} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class IdTokenRules
    {
        /**
         * @param list<string> $issuers
         * @param list<string> $audiences
         * @param list<string> $algorithms
         * @param array{leeway?: ?int, maxAge?: ?int, lifetime?: ?int, fewestRsaBits?: ?int, profile?: ?string} $within
         * @param array<string> $claims
         */
        public function __construct(
            array $issuers,
            array $audiences,
            ?string $party,
            #[SensitiveParameter]
            ?string $nonce,
            array $algorithms,
            array $within,
            #[SensitiveParameter]
            array $claims,
        ) {
        }

        /**
         * These rules, and the access token issued with the token, which its `at_hash` has to name where it
         * carries one.
         */
        public function withAccessToken(#[SensitiveParameter] string $token): self
        {
        }

        /**
         * These rules, and the authorization code issued with the token, which its `c_hash` has to name where it
         * carries one.
         */
        public function withCode(#[SensitiveParameter] string $code): self
        {
        }

        /**
         * These rules, and that the token carries the hash of what they name as issued with it: its `at_hash`
         * where an access token is given, and its `c_hash` where a code is.
         */
        public function withRequiredHashes(): self
        {
        }

        /**
         * What `$token` says, where one of `$keys` signed it and it keeps to the rules at the time `$clock` tells:
         * PHP's own, where it is left out.
         *
         * @throws Refused
         */
        public function check(
            #[SensitiveParameter]
            string $token,
            Jwks $keys,
            \Lunarlight\Clock\Clock|\Psr\Clock\ClockInterface|null $clock = null,
        ): IdToken {
        }

        /** @throws Refused */
        public function screen(
            #[SensitiveParameter]
            string $token,
            \Lunarlight\Clock\Clock|\Psr\Clock\ClockInterface|null $clock = null,
        ): Screened {
        }

        /**
         * @return array{rules: string, nonce?: string, accessToken?: string, code?: string} what it holds, each
         *                                                                                   credential as its redaction
         */
        public function __debugInfo(): array
        {
        }
    }

    final class Screened
    {
        public readonly string $issuer;

        public readonly ?string $keyId;
    }

    final class IdToken
    {
        public readonly string $issuer;

        public readonly Verified $verified;

        public function subject(): string
        {
        }

        public function claim(string $name): ?string
        {
        }

        /**
         * @return array{issuer: string, subject: string, claims: string} what it holds, each credential as its
         *                                                                redaction
         */
        public function __debugInfo(): array
        {
        }
    }

    final class BotFramework
    {
        public readonly string $appId;

        /** `public` or `us_government`. */
        public readonly string $cloud;

        /** @throws ValueError where `$cloud` is neither `public` nor `us_government` */
        public function __construct(string $appId, ?string $cloud = null)
        {
        }

        /**
         * The token the activity carries, where one of `$keys` endorsed for `$channel`, such as `msteams`,
         * signed it and it keeps to the cloud's rules for the bot at the time `$clock` tells: PHP's own, where
         * it is left out. Its `serviceurl` claim, in lower case as the Bot Connector writes it, names the
         * service the activity is answered through, which the activity names too, as its `serviceUrl`.
         *
         * Its id is no delivery's id: the Bot Connector sends one token with every activity while it lasts,
         * about an hour, so `once` is not for a Bot Framework token, and would refuse every activity after
         * the first. One the Connector sends again is told by the activity's own `id`. That refuses no
         * replay: nothing signs the body, so whoever has seen the token writes any `id` they like for as
         * long as it lasts.
         *
         * @param array<array<?string>|string|null> $headers
         *
         * @throws Refused
         */
        public function verify(
            #[SensitiveParameter]
            array $headers,
            Jwks $keys,
            string $channel,
            \Lunarlight\Clock\Clock|\Psr\Clock\ClockInterface|null $clock = null,
        ): IdToken {
        }

        /**
         * The keys of `$keys` endorsed for `$channel`, and the ids of those published for other channels
         * alone: a token naming one of them is refused as `unknown_key`, as one naming no published key is,
         * and `passesOver` tells the two apart.
         *
         * @throws Refused of `unusable_key` where the set is not one
         */
        public static function endorsement(Jwks $keys, string $channel): Endorsement
        {
        }
    }

    final class Endorsement
    {
        /** @var list<?string> each key endorsed for the channel, by its id, null for one that names none */
        public readonly array $endorsed;

        /** @var list<string> the id of each published key not endorsed for the channel, once each */
        public readonly array $passedOver;

        /** Whether `$id` names a key the set publishes for other channels alone. */
        public function passesOver(string $id): bool
        {
        }
    }
}
