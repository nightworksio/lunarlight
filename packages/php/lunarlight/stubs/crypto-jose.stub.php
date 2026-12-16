<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: JSON Web Keys, one at a time and as a set. The stubs
// of `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and
// method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use Lunarlight\Secret\Secret;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * One JSON Web Key: the key, public, private or shared, and its `kid`, `alg` and `use`. A dump
     * shows its kind, its id and its key's redaction, it has no string, and it cannot be serialised.
     */
    final class Jwk
    {
        private function __construct() {}

        /** @throws KeyError where `json` is no JWK of a key read here */
        public static function read(#[SensitiveParameter] string $json): self {}

        /** @throws KeyError as {@see Jwk::read()}, naming the secret */
        public static function readSecret(#[SensitiveParameter] Secret $json): self {}

        /** The JWK of the public key `key`, for a set that is published, or null for an ML-DSA key. */
        public static function publicOf(PublicKey $key): ?self {}

        /** The same key, named `id` by its `kid`. */
        public function withId(string $id): self {}

        /** The same key, for `algorithm` alone by its `alg`, its JWS name, or none where JWS gives it none. */
        public function withAlgorithm(Algorithm $algorithm): self {}

        /** The same key, for `usage` alone by its `use`: `sig` or `enc`. */
        public function withUsage(string $usage): self {}

        /**
         * The key as a set publishes it: its public members, and its `kid`, `alg` and `use`, in the
         * order of their names, with no whitespace; null for a shared key or an ML-DSA key. A private
         * key is written as its public half alone.
         */
        public function toPublicJson(): ?string {}

        public function id(): ?string {}

        public function algorithm(): ?string {}

        public function usage(): ?string {}

        public function kind(): KeyKind {}

        public function public(): ?PublicKey {}

        public function private(): ?PrivateKey {}

        public function shared(): ?SharedKey {}

        /** The key it signs with, or null for a public key alone. */
        public function signing(): SharedKey|PrivateKey|null {}

        /** The key it checks a signature with. */
        public function verifying(): SharedKey|PublicKey {}

        /** Whether `algorithm` signs or checks with it: its kind, its `alg` and its `use`. */
        public function fits(Algorithm $algorithm): bool {}

        /**
         * What a dump shows of it: its kind, its id, and its private or shared key's redaction.
         *
         * @return array{kind: string, id: ?string, key: ?string}
         */
        public function __debugInfo(): array {}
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
        public function __construct() {}

        /**
         * The same limits, reading at most `bytes` bytes of JSON.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self {}

        /**
         * The same limits, reading a set of at most `keys` keys, those passed over among them.
         *
         * @throws ValueError where `keys` is below 0
         */
        public function keys(int $keys): self {}

        public function mostBytes(): int {}

        public function mostKeys(): int {}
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
        private function __construct() {}

        /**
         * The keys of the set `json` holds, within `limits`, or the reader's own.
         *
         * @throws KeyError where it passes a limit, or is not a JSON object with a list of `keys`
         */
        public static function read(#[SensitiveParameter] string $json, ?Limits $limits = null): self {}

        /**
         * A set of `keys`, in their order, to be published with {@see JwkSet::toJson()}.
         *
         * @param list<Jwk> $keys
         *
         * @throws TypeError where one of them is no Jwk
         */
        public static function of(array $keys): self {}

        /** The same set with `key` after its keys. */
        public function with(Jwk $key): self {}

        /**
         * The set as an issuer publishes it, `{"keys":[…]}`, each key as {@see Jwk::toPublicJson()}
         * writes it, a shared key or an ML-DSA key left out.
         */
        public function toJson(): string {}

        /** The first key whose `kid` is `id`. */
        public function find(string $id): ?Jwk {}

        /**
         * Every key that was read, in the order of the set.
         *
         * @return list<Jwk>
         */
        public function keys(): array {}

        /** The one key that was read, where the set holds exactly one. */
        public function only(): ?Jwk {}

        /** How many members of the set were passed over. */
        public function skipped(): int {}

        /** Whether a member the set passed over has the `kid` `id`. */
        public function skips(string $id): bool {}

        /**
         * What a dump shows of it: how many keys it read and passed over.
         *
         * @return array{keys: int, skipped: int}
         */
        public function __debugInfo(): array {}
    }
}
