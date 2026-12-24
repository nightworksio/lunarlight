<?php

// The classes ext-lunarlight registers for `crypto` where the build carries `crypto-rustcrypto`,
// under `Lunarlight\Crypto\`, as PHP declares them, for an analysis and for an editor: a certificate
// and its private key written in a PKCS#12 bundle, and what a bundle is written under. The stubs of
// `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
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

    /** A certificate and its private key written in a PKCS#12 bundle (RFC 7292). */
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
    final class BundleError extends InvalidArgumentException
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
    }
}
