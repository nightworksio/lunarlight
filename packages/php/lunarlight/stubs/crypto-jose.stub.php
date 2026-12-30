<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: JSON Web Keys, one at a time and as a set, and JSON
// Web Signatures and the claims of a JWT. The stubs of `crypto` are a file for each part of it,
// `crypto-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves
// by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * One JSON Web Key: the key, public, private or shared, and its `kid`, `alg` and `use`. A dump
     * shows its kind, its id and its key's redaction, it has no string, and it cannot be serialised.
     */
    final class Jwk
    {
        private function __construct()
        {
        }

        /** @throws KeyError where `json` is no JWK of a key read here, or names a member twice */
        public static function read(#[SensitiveParameter] string $json): self
        {
        }

        /** @throws KeyError as {@see Jwk::read()}, naming the secret */
        public static function readSecret(#[SensitiveParameter] Secret $json): self
        {
        }

        /** The JWK of the public key `key`, for a set that is published, or null for an ML-DSA key. */
        public static function publicOf(PublicKey $key): ?self
        {
        }

        /** The same key, named `id` by its `kid`. */
        public function withId(string $id): self
        {
        }

        /** The same key, for `algorithm` alone by its `alg`, its JWS name, or none where JWS gives it none. */
        public function withAlgorithm(Algorithm $algorithm): self
        {
        }

        /** The same key, for `usage` alone by its `use`: `sig` or `enc`. */
        public function withUsage(string $usage): self
        {
        }

        /**
         * The key as a set publishes it: its public members, and its `kid`, `alg` and `use`, in the
         * order of their names, with no whitespace; null for a shared key or an ML-DSA key. A private
         * key is written as its public half alone.
         */
        public function toPublicJson(): ?string
        {
        }

        public function id(): ?string
        {
        }

        public function algorithm(): ?string
        {
        }

        public function usage(): ?string
        {
        }

        public function kind(): KeyKind
        {
        }

        public function public(): ?PublicKey
        {
        }

        public function private(): ?PrivateKey
        {
        }

        public function shared(): ?SharedKey
        {
        }

        /** The key it signs with, or null for a public key alone. */
        public function signing(): SharedKey|PrivateKey|null
        {
        }

        /** The key it checks a signature with. */
        public function verifying(): SharedKey|PublicKey
        {
        }

        /** Whether `algorithm` signs or checks with it: its kind, its `alg` and its `use`. */
        public function fits(Algorithm $algorithm): bool
        {
        }

        /**
         * What a dump shows of it: its kind, its id, and its private or shared key's redaction.
         *
         * @return array{kind: string, id: ?string, key: ?string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * How much of a JWK set is read: how many bytes of JSON, and how many keys, those passed over
     * among them. A set past its bounds is refused whole.
     */
    final class Limits
    {
        /** The most bytes of JSON read, unless the limits say otherwise: 256 KiB. */
        public const int MOST_BYTES = 262_144;

        /** The most keys in a set, those passed over among them, unless the limits say otherwise. */
        public const int MOST_KEYS = 64;

        /** The reader's own limits. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes of JSON.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading a set of at most `keys` keys, those passed over among them.
         *
         * @throws ValueError where `keys` is below 0
         */
        public function keys(int $keys): self
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostKeys(): int
        {
        }
    }

    /**
     * The keys of a JWK set, as an issuer publishes them. A member of a type, a curve or a form that
     * is not read here is passed over, as RFC 7517 asks, so one new key does not stop the others
     * from being found. A set may be read from a private keystore, so it is held as a {@see Jwk}
     * is: a dump shows how many keys it read and passed over, it has no string, and it cannot be
     * serialised.
     */
    final class JwkSet
    {
        private function __construct()
        {
        }

        /**
         * The keys of the set `json` holds, within `limits`, or the reader's own.
         *
         * @throws KeyError where it passes a limit, is not a JSON object with a list of `keys`, or
         *                  names a member twice, in the set or in one of its keys
         */
        public static function read(#[SensitiveParameter] string $json, ?Limits $limits = null): self
        {
        }

        /**
         * A set of `keys`, in their order, to be published with {@see JwkSet::toJson()}.
         *
         * @param list<Jwk> $keys
         *
         * @throws TypeError where one of them is no Jwk
         */
        public static function of(#[SensitiveParameter] array $keys): self
        {
        }

        /** The same set with `key` after its keys. */
        public function with(#[SensitiveParameter] Jwk $key): self
        {
        }

        /**
         * The set as an issuer publishes it, `{"keys":[…]}`, each key as {@see Jwk::toPublicJson()}
         * writes it, a shared key or an ML-DSA key left out.
         */
        public function toJson(): string
        {
        }

        /** The first key whose `kid` is `id`. */
        public function find(string $id): ?Jwk
        {
        }

        /**
         * Every key that was read, in the order of the set.
         *
         * @return list<Jwk>
         */
        public function keys(): array
        {
        }

        /** The one key that was read, where the set holds exactly one. */
        public function only(): ?Jwk
        {
        }

        /** How many members of the set were passed over. */
        public function skipped(): int
        {
        }

        /** Whether a member the set passed over has the `kid` `id`. */
        public function skips(string $id): bool
        {
        }

        /**
         * What a dump shows of it: how many keys it read and passed over.
         *
         * @return array{keys: int, skipped: int}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** What a token in the compact form signs, and how it is written and signed. Only its static methods are called. */
    final class Jws
    {
        /** The most bytes a token is read from, unless the caller says otherwise. */
        public const int MOST_COMPACT_BYTES = 16_384;

        /** The most bytes of a signature: one by the longest RSA key a signature is checked with. */
        public const int MOST_SIGNATURE_BYTES = 1024;

        private function __construct()
        {
        }

        /** What a token signs: `header` and `payload`, each in base64url, joined by a dot. */
        public static function signingInput(string $header, #[SensitiveParameter] string $payload): string
        {
        }

        /**
         * The token of `input`, what a token signs, and `signature`: the input, a dot, and the
         * signature. It is a bearer's credential, so a Secret, as {@see Jws::sign()} answers one.
         */
        public static function compact(
            #[SensitiveParameter]
            string $input,
            #[SensitiveParameter]
            string $signature,
        ): Secret {
        }

        /**
         * The token of `header` and `payload` signed by `key` under `algorithm`, as
         * {@see Signer::sign()} takes a key: a bearer's credential, so a Secret.
         *
         * @throws CryptoError as {@see Signer::sign()} refuses the key or the algorithm
         * @throws TypeError for a key of another type
         */
        public static function sign(
            Algorithm $algorithm,
            #[SensitiveParameter]
            SharedKey|PrivateKey|Secret $key,
            string $header,
            #[SensitiveParameter]
            string $payload,
        ): Secret {
        }

        /**
         * The header of a JWT signed under `algorithm`: `alg`, `typ` and `kid` where one is given, in
         * that order with no space; null where JWS gives the algorithm no name. `typ` is `JWT` unless a
         * type of its own is given for the kind of JWT it is (RFC 8725, section 3.11), such as
         * `invite+jwt`.
         */
        public static function jwtHeader(Algorithm $algorithm, ?string $kid = null, ?string $typ = null): ?string
        {
        }
    }

    /**
     * A token in the compact form, read and found in its form. It is a bearer's credential, so it is
     * held as a secret: a dump shows the algorithm and the key its header names alone, it has no
     * string, and it cannot be serialised.
     */
    final class Compact
    {
        private function __construct()
        {
        }

        /**
         * The token `token`, of at most `most` bytes, or {@see Jws::MOST_COMPACT_BYTES}.
         *
         * @throws JwsError where it is not in its form
         * @throws ValueError where `most` is below 0
         */
        public static function read(#[SensitiveParameter] string $token, ?int $most = null): self
        {
        }

        /** What the signature is made over: the header and the payload as presented, and the dot. */
        public function signingInput(): string
        {
        }

        /** The header's member `name`, where it is text. */
        public function member(string $name): ?string
        {
        }

        /** The key the header names, its `kid`. */
        public function keyId(): ?string
        {
        }

        public function payload(): string
        {
        }

        public function signature(): string
        {
        }

        /**
         * The claims the token makes of itself, its payload as `json_decode($payload, true)` reads
         * it, without its signature checked: whoever the token is for checks it.
         *
         * @return array<string, mixed>
         *
         * @throws JwsError of `malformed` where the signature is empty, or the payload is no JSON
         *                  object or names a member twice, however deep
         */
        public function unverifiedClaims(): array
        {
        }

        /**
         * The algorithm the header names, where it is one of `accepted` and the header marks no
         * member as critical.
         *
         * @param list<Algorithm> $accepted
         *
         * @throws JwsError of `critical` or `algorithm`
         * @throws TypeError where one of `accepted` is no Algorithm
         */
        public function algorithm(array $accepted): Algorithm
        {
        }

        /**
         * The key of `keys` the token is checked with under `algorithm`.
         *
         * @throws JwsError of `unknown_key`, `unusable_key` or `unfit_key`
         */
        public function key(#[SensitiveParameter] JwkSet $keys, Algorithm $algorithm): Jwk
        {
        }

        /**
         * Checks that the token's signature is `key`'s under `algorithm`.
         *
         * @throws JwsError of `unfit_key`, `malformed`, `unusable_key` or `wrong_signature`
         */
        public function verify(Algorithm $algorithm, #[SensitiveParameter] Jwk $key): void
        {
        }

        /**
         * The certificates the header's `x5c` carries, the key's own first: one to
         * {@see Certificate::MOST_CHAIN}, each in base64 with its padding.
         *
         * @return list<Certificate>
         *
         * @throws JwsError of `unknown_key` where it carries none, and of `malformed` where they are not
         */
        public function certificates(): array
        {
        }

        /**
         * Checks that the token's signature is under `algorithm` by the key of the first certificate
         * its `x5c` carries, once `check` finds the chain vouches for that key, and answers that
         * certificate. A token never chooses whom it trusts: the roots are the check's. It is refused as
         * {@see Compact::certificates()} refuses, as `chain` where the chain does not vouch for its key,
         * and as {@see Compact::verify()} refuses.
         *
         * @throws JwsError where it is refused
         */
        public function verifyChained(Algorithm $algorithm, Check $check): Certificate
        {
        }

        /**
         * What a dump shows of it: the algorithm and the key its header names.
         *
         * @return array{alg: ?string, kid: ?string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A JWT's claims, in the order they are added, written as the bytes a token signs, the same in
     * every language. A dump shows their names and nothing they say, they have no string, and they
     * cannot be serialised.
     */
    final class Claims
    {
        /** No claims. */
        public function __construct()
        {
        }

        /** The same claims, with `name` set to the text `value` after those they have. */
        public function text(string $name, #[SensitiveParameter] string $value): self
        {
        }

        /** The same claims, with `name` set to the whole number `value` after those they have. */
        public function number(string $name, #[SensitiveParameter] int $value): self
        {
        }

        /**
         * The claims as a token's payload, with no space, in a Secret, as a claim may be a credential;
         * null where a name is given twice.
         */
        public function written(): ?Secret
        {
        }

        /**
         * What a dump shows of them: their names, in their order.
         *
         * @return array{names: list<string>}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a token is refused, by the name each has in every language, in the order they are asked. */
    enum JwsReason: string
    {
        /** The token is not in its form, or its signature is longer than any algorithm makes. */
        case Malformed = 'malformed';

        /** The header names an algorithm that is not accepted, or none. */
        case Algorithm = 'algorithm';

        /** The header marks a member as critical: an extension that is not understood here. */
        case Critical = 'critical';

        /** The header names a key the set does not hold, or none where it holds more than one. */
        case UnknownKey = 'unknown_key';

        /** The key that was found is not one for the algorithm. */
        case UnfitKey = 'unfit_key';

        /** The key that was named cannot be used: the set passed it over, or it is refused. */
        case UnusableKey = 'unusable_key';

        /** The signature is not the key's signature of what the token signs. */
        case WrongSignature = 'wrong_signature';

        /** The certificates the token carries do not vouch for its key, as the error's `chain()` says. */
        case Chain = 'chain';
    }

    /**
     * A token that was refused: why. It names what is wrong and never a part of the token. Only the
     * extension makes one. Where the extension carries `problem`, it explains itself as the problem
     * its caller sees.
     */
    final class JwsError extends RuntimeException implements Explain, Refusal
    {
        /** Why the token was refused. */
        public readonly JwsReason $reason;

        private function __construct()
        {
        }

        public function reason(): JwsReason
        {
        }

        /**
         * Why, in `snake_case`: the name of the reason, the same in every language, and the chain's
         * where the certificates do not vouch for the key.
         */
        public function kind(): string
        {
        }

        /** Why the certificates the token carries do not vouch for its key, or null for another reason. */
        public function chain(): ?ChainReason
        {
        }

        /** This refusal, explained as the problem `code`, with its message as the detail. */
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
}
