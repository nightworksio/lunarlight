<?php

// The classes ext-lunarlight registers for `crypto` where the build carries `crypto-rustcrypto`,
// under `Lunarlight\Crypto\`, as PHP declares them, for an analysis and for an editor: a certificate
// and its private key written in a PKCS#12 bundle and read from one, and what each is done under. The stubs of
// `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * What a bundle is written under: a password, which may be empty, a name it files the certificate
     * and its key under, and the iterations each of its keys is derived with, held to the floor
     * unless {@see Bundling::belowFloor()} says otherwise. Each method answers a bundling anew. It
     * holds the password, so a dump shows its redaction, it has no string, and it cannot be
     * serialised.
     */
    final class Bundling
    {
        private function __construct()
        {
        }

        /**
         * A bundle under `password`, filed under no name, its keys derived with {@see Pkcs12::ITERATIONS}.
         *
         * @throws ValueError where the password is not UTF-8
         */
        public static function of(#[SensitiveParameter] Secret $password): self
        {
        }

        /** The same bundling, the certificate and its key filed under `name`. */
        public function named(string $name): self
        {
        }

        /**
         * The same bundling, each of its keys derived with `iterations`.
         *
         * @throws ValueError where it is below zero or past 32 bits
         */
        public function iterated(int $iterations): self
        {
        }

        /**
         * The same bundling, written even where its iterations are fewer than the floor: for a test,
         * and for a reader that takes fewer and cannot be changed.
         */
        public function belowFloor(): self
        {
        }

        public function name(): ?string
        {
        }

        public function iterations(): int
        {
        }

        /** Whether a bundle is refused below the floor. */
        public function floored(): bool
        {
        }

        /**
         * What a dump shows of it: the password's redaction, its name, its iterations and whether it
         * is held to the floor.
         *
         * @return array{password: string, name: ?string, iterations: int, floored: bool}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** A certificate and its private key written in a PKCS#12 bundle (RFC 7292), and read from one. */
    final class Pkcs12
    {
        /** The iterations each key of a bundle is derived with, where the bundling names no other. */
        public const int ITERATIONS = 10000;

        /** The fewest iterations a key of a bundle is derived with, unless the bundling asks by name. */
        public const int FLOOR_ITERATIONS = 10000;

        /** The most iterations a key of a bundle is derived with. */
        public const int MOST_ITERATIONS = 100000;

        /** The bytes of each salt and each IV a bundle is written with. */
        public const int SALT_LENGTH = 16;

        /** The most bytes a bundle is read from. */
        public const int MOST_BYTES = 262144;

        /** The most bags a bundle is read with, those inside others among them. */
        public const int MOST_BAGS = 64;

        /** How deep bags are read inside others, the outermost the first. */
        public const int MOST_DEPTH = 4;

        /**
         * The most iterations a bundle's keys are derived with in all, those of each key and each IV
         * counted, unless the unbundling asks.
         */
        public const int MOST_READ_ITERATIONS = 1000000;

        private function __construct()
        {
        }

        /**
         * `certificate` and `key` in a bundle written as `bundling` says, its salts and IVs drawn from
         * `random`, PHP's own where it is left out. It holds the private key, so it is a secret, named
         * as the key is.
         *
         * @throws BundleError of `iterations`, `below_floor`, `name` or `unpaired`, asked in that order
         * @throws CryptoError where the key's public half cannot be worked out or no bytes are drawn
         * @throws TypeError for a randomizer of another type
         */
        public static function bundled(
            Certificate $certificate,
            #[SensitiveParameter]
            PrivateKey $key,
            #[SensitiveParameter]
            Bundling $bundling,
            ?Randomizer $random = null,
        ): Secret {
        }

        /**
         * The private key and the certificates of `bundle`, a bundle anybody wrote, read as
         * `unbundling` says. Its MAC is compared in constant time before anything in it is decrypted.
         *
         * @throws UnbundleError of the first thing that refuses it
         * @throws CryptoError where its key's public half cannot be worked out
         */
        public static function unbundled(
            #[SensitiveParameter]
            Secret $bundle,
            #[SensitiveParameter]
            Unbundling $unbundling,
        ): Unbundled {
        }
    }

    /** An algorithm older bundles are written under, read only where the caller allows it by name. */
    enum OldAlgorithm: string
    {
        /** SHA-1, in the MAC of a bundle or in the HMAC PBKDF2 derives a key with. */
        case Sha1 = 'sha1';

        /** Triple DES under three keys. */
        case TripleDes = 'triple_des';

        /** RC2 of 40 or 128 bits. What is under the key of 40 bits is as good as public. */
        case Rc2 = 'rc2';
    }

    /**
     * How a bundle is read: by which password, which may be empty, within how many iterations in all,
     * and under which old algorithms, none unless {@see Unbundling::allowing()} names them. Each
     * method answers an unbundling anew. It holds the password, so a dump shows its redaction, it has
     * no string, and it cannot be serialised.
     */
    final class Unbundling
    {
        private function __construct()
        {
        }

        /**
         * A reading by `password`, within {@see Pkcs12::MOST_READ_ITERATIONS}.
         *
         * @throws ValueError where the password is not UTF-8
         */
        public static function of(#[SensitiveParameter] Secret $password): self
        {
        }

        /**
         * The same reading, within `iterations` in all, those of each key and each IV that is derived
         * counted.
         *
         * @throws ValueError where it is below zero or past 32 bits
         */
        public function within(int $iterations): self
        {
        }

        /**
         * The same reading, under each of `allowed` and no other old algorithm.
         *
         * @param list<OldAlgorithm> $allowed
         *
         * @throws TypeError where one of them is no OldAlgorithm
         */
        public function allowing(array $allowed): self
        {
        }

        /**
         * What a dump shows of it: the password's redaction, its iterations and what it allows.
         *
         * @return array{password: string, iterations: int, allowed: list<string>}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * What a bundle holds. It holds the private key, so a dump shows its redaction, it has no string,
     * and it cannot be serialised.
     */
    final class Unbundled
    {
        private function __construct()
        {
        }

        /** The private key, named as the bundle is, or null where the bundle holds none. */
        public function key(): ?PrivateKey
        {
        }

        /** @return list<Certificate> the key's own first, where there is a key */
        public function certificates(): array
        {
        }

        /**
         * What a dump shows of it: the key's redaction, and how many certificates it holds.
         *
         * @return array{key: ?string, certificates: int}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a bundle is not read. */
    enum UnbundleReason: string
    {
        /** It is longer than a bundle is read from, or holds more bags or deeper ones. */
        case TooLarge = 'too_large';

        /** It is not one bundle in DER. */
        case Malformed = 'malformed';

        /** It has no MAC, so nothing says it is what its writer wrote. */
        case Unauthenticated = 'unauthenticated';

        /** It is written under an old algorithm the unbundling did not allow. */
        case OldAlgorithm = 'old_algorithm';

        /** It is written under an algorithm, or holds a kind of value, that is not read here. */
        case Unsupported = 'unsupported';

        /** Its keys are derived with no iterations, or with more than it is read within. */
        case Iterations = 'iterations';

        /** The password is another, or the bundle is not as it was written. */
        case WrongPassword = 'wrong_password';

        /** Its MAC holds, and a value in it does not decrypt. */
        case Undeciphered = 'undeciphered';

        case UnreadableKey = 'unreadable_key';

        case UnreadableCertificate = 'unreadable_certificate';

        /** It holds more than one private key. */
        case SeveralKeys = 'several_keys';

        /** It holds certificates, and none of them is its key's. */
        case Unpaired = 'unpaired';
    }

    /**
     * A bundle that is not read: why. It names what is wrong and never the password or the key. Only
     * the extension makes one.
     */
    final class UnbundleError extends InvalidArgumentException implements Refusal
    {
        /** Why the bundle is not read. */
        public readonly UnbundleReason $reason;

        private function __construct()
        {
        }

        public function reason(): UnbundleReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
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

    /** Why a bundle is not written. */
    enum BundleReason: string
    {
        /** The iterations are none, or more than {@see Pkcs12::MOST_ITERATIONS}. */
        case Iterations = 'iterations';

        /** The iterations are fewer than the floor, and the bundling did not ask for that by name. */
        case BelowFloor = 'below_floor';

        /** The name is empty, or holds a character past Unicode's first plane. */
        case Name = 'name';

        /** The key is not the one the certificate is for. */
        case Unpaired = 'unpaired';
    }

    /**
     * A bundle that is not written: why. It names what is wrong and never the password or the key.
     * Only the extension makes one.
     */
    final class BundleError extends InvalidArgumentException implements Refusal
    {
        /** Why the bundle is not written. */
        public readonly BundleReason $reason;

        private function __construct()
        {
        }

        public function reason(): BundleReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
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
