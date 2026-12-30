<?php

// The classes ext-lunarlight registers for `openid`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\OpenId\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method, and a dump shows its
// redaction. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\OpenId {
    use DateTimeImmutable;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use Throwable;

    /** Which time of a token is not accepted. */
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

    /** Why a token is refused. */
    enum Reason: string
    {
        case Malformed = 'malformed';
        case WrongSignature = 'wrong_signature';
        case OutsideTolerance = 'outside_tolerance';
        case UnusableKey = 'unusable_key';
        case UnknownKey = 'unknown_key';
        case Algorithm = 'algorithm';
        case Critical = 'critical';
        case UnfitKey = 'unfit_key';
        case WrongIssuer = 'wrong_issuer';
        case WrongAudience = 'wrong_audience';
        case WrongNonce = 'wrong_nonce';
        case StaleSignIn = 'stale_sign_in';
        case WrongClaim = 'wrong_claim';

        /** What a refusal of the reason says, about `$what`, in the engine's words. */
        public function message(string $what, ?Timing $timing = null): string
        {
        }
    }

    /** Why a token is refused. Answer every one the same way, and keep the reason for your own log. */
    final class Refused extends RuntimeException implements Explain, Refusal
    {
        public readonly Reason $reason;

        /** The token that is not in its form, or the claim whose pattern it does not match. */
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

    final class Rules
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
         * What `$token` says, where a key of `$jwks`, the issuer's set as it publishes it, signed it and it
         * keeps to the rules at the time `$clock` tells: PHP's own, where it is left out.
         *
         * @throws Refused of `unusable_key` where `$jwks` is not a JSON object with a list of `keys`
         */
        public function check(
            #[SensitiveParameter]
            string $token,
            #[SensitiveParameter]
            string $jwks,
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

        /** `openid:` and the SHA-256 of what its signature covers, which a store takes it once by. */
        public readonly string $id;

        /** Its expiry and the leeway after it, which a store remembers it until at least. */
        public readonly DateTimeImmutable $until;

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
}
