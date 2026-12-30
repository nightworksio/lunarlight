<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: a password's hash as other programs write and read it,
// Argon2id, bcrypt and Qt's PBKDF2-SHA512, how one is made and the bounds a stranger's is read
// within. The stubs of `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain
// value is a `readonly` property, which the extension serves by a getter. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * How a password is hashed and what each hash costs, held to the floor of cost unless
     * {@see Hashing::belowFloor()} says otherwise. Each factory answers a way of hashing anew.
     */
    final class Hashing
    {
        /** The least work of an Argon2id hash that is made: its memory in KiB times its passes. */
        public const int FLOOR_ARGON2_WORK = 35840;

        /** The least cost of a bcrypt hash that is made. */
        public const int FLOOR_BCRYPT_COST = 10;

        /** The fewest iterations of a Qt hash that is made. */
        public const int FLOOR_QT_ITERATIONS = 10000;

        private function __construct()
        {
        }

        /**
         * Argon2id of `memory` KiB, `passes` passes and `lanes` lanes, each at OWASP's where it is left
         * out: 19 MiB, two passes and one lane.
         *
         * @throws ValueError where one is below zero or past 32 bits
         */
        public static function argon2id(?int $memory = null, ?int $passes = null, ?int $lanes = null): self
        {
        }

        /**
         * bcrypt at `cost`, 10 where it is left out, as PHP makes it.
         *
         * @throws ValueError where it is below zero or past 32 bits
         */
        public static function bcrypt(?int $cost = null): self
        {
        }

        /**
         * Qt's PBKDF2-SHA512 at `iterations`, the 100,000 a Qt program checks with where it is left out.
         *
         * @throws ValueError where it is below zero or past 32 bits
         */
        public static function qtPbkdf2Sha512(?int $iterations = null): self
        {
        }

        /** Its name, the same in every language: `argon2id`, `bcrypt` or `qt-pbkdf2-sha512`. */
        public function name(): string
        {
        }

        /** The memory of an Argon2id hash, in KiB, or null. */
        public function memory(): ?int
        {
        }

        /** The passes of an Argon2id hash, or null. */
        public function passes(): ?int
        {
        }

        /** The lanes of an Argon2id hash, or null. */
        public function lanes(): ?int
        {
        }

        /** The cost of a bcrypt hash, or null. */
        public function cost(): ?int
        {
        }

        /** The iterations of a Qt hash, or null. */
        public function iterations(): ?int
        {
        }

        /**
         * Whether a hash made this way costs at least the floor. A hash that is read is not held to
         * it, so that a password set long ago still checks; asked of {@see PasswordHash::hashing()}
         * once the password checks, it says whether to make the hash again at today's cost.
         */
        public function meetsFloor(): bool
        {
        }

        /**
         * The same way of hashing, made even where it costs less than the floor: for a test, and for a
         * program that writes hashes another system checks at a lower cost it cannot change.
         */
        public function belowFloor(): self
        {
        }

        /** Whether a hash made this way is refused below the floor. */
        public function floored(): bool
        {
        }

        /**
         * What a dump shows of it: its name, its parameters and whether it is held to the floor.
         *
         * @return array<string, bool|int|string>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The bounds a stranger's hash is read within, so that checking a password against it costs no
     * more than the caller allows. Each method answers bounds anew.
     */
    final class PasswordLimits
    {
        /** The bounds by default: Argon2id of at most 256 MiB, 32 passes and 16 lanes, bcrypt of cost 16. */
        public function __construct()
        {
        }

        /** @throws ValueError where it is below zero or past 32 bits */
        public function memory(int $memory): self
        {
        }

        /** @throws ValueError where it is below zero or past 32 bits */
        public function passes(int $passes): self
        {
        }

        /** @throws ValueError where it is below zero or past 32 bits */
        public function lanes(int $lanes): self
        {
        }

        /** @throws ValueError where it is below zero or past 32 bits */
        public function cost(int $cost): self
        {
        }

        /** The most memory of an Argon2id hash that is read, in KiB. */
        public function mostMemory(): int
        {
        }

        public function mostPasses(): int
        {
        }

        public function mostLanes(): int
        {
        }

        /** The highest cost of a bcrypt hash that is read. */
        public function mostCost(): int
        {
        }
    }

    /**
     * A password's hash, with the salt and the parameters it was made with. Whoever holds it can guess
     * against it, so it is held as a secret: a dump shows how it was made alone, it has no string, it
     * cannot be serialised, and its written form leaves it only as a Secret.
     */
    final class PasswordHash
    {
        /** The bytes of salt a hash is made with. */
        public const int SALT_LENGTH = 16;

        /** The most bytes of a password bcrypt reads. */
        public const int MOST_BCRYPT_BYTES = 72;

        /** The fewest characters of a password a person chooses, for a program that sets no other. */
        public const int FEWEST_PASSWORD_CHARS = 8;

        /** The most bytes of a password that is chosen or checked, for a program that sets no other. */
        public const int MOST_PASSWORD_BYTES = 1024;

        /** The iterations a Qt hash is read with unless the caller says otherwise: the form names none. */
        public const int QT_ITERATIONS = 100000;

        /** The most bytes of a hash's text that is read. */
        public const int MOST_WRITTEN_BYTES = 256;

        private function __construct()
        {
        }

        /**
         * The hash `text` writes, in any of the three forms, held to `limits`, and a Qt hash read at
         * `qt_iterations`, {@see self::QT_ITERATIONS} where it is left out.
         *
         * @throws PasswordError of `malformed`, `unsupported`, `invalid` or `too_costly`, asked in that order
         * @throws ValueError where `qt_iterations` is below zero or past 32 bits
         */
        public static function read(
            #[SensitiveParameter]
            string $text,
            ?PasswordLimits $limits = null,
            ?int $qt_iterations = null,
        ): self {
        }

        /**
         * The hash of `password` made as `hashing` says, salted with {@see self::SALT_LENGTH} bytes
         * drawn from `random`, PHP's own where it is left out.
         *
         * @throws PasswordError of `unsalted` where the randomizer gives no bytes, else as salted()
         * @throws TypeError for a randomizer of another type
         */
        public static function make(
            Hashing $hashing,
            #[SensitiveParameter]
            Secret $password,
            ?Randomizer $random = null,
        ): self {
        }

        /**
         * The hash of `password` made as `hashing` says with `salt`: the same hash every time.
         *
         * @throws PasswordError of `too_long`, `nul_byte`, `invalid` or `below_floor`, asked in that order
         * @throws ValueError where the password is not UTF-8
         */
        public static function salted(
            Hashing $hashing,
            #[SensitiveParameter]
            Secret $password,
            #[SensitiveParameter]
            string $salt,
        ): self {
        }

        /**
         * Whether `password` is the one it was made of, compared in time that says nothing of where it
         * differs. bcrypt checks the first 72 bytes of a password, as every implementation does.
         *
         * @throws ValueError where the password is not UTF-8
         */
        public function verifies(#[SensitiveParameter] Secret $password): bool
        {
        }

        /** How it was made, held to the floor. */
        public function hashing(): Hashing
        {
        }

        /** The hash in its form, as the program that reads it reads it: a secret. */
        public function written(): Secret
        {
        }

        /** Whether `other` is the same hash, its hash compared in time that says nothing of where. */
        public function sameAs(#[SensitiveParameter] self $other): bool
        {
        }

        /**
         * What a dump shows of it: how it was made, and nothing of its salt or its hash.
         *
         * @return array<string, int|string>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a hash is not read or made. */
    enum PasswordReason: string
    {
        /** The text is none of the forms, or written in a spelling none writes. */
        case Malformed = 'malformed';

        /** The text is a form of another variant or version. */
        case Unsupported = 'unsupported';

        /** The hash costs more than the limits it was read within allow. */
        case TooCostly = 'too_costly';

        /** No hash is made with the parameters or the salt. */
        case Invalid = 'invalid';

        /** The hash would cost less than the floor, and the way of hashing is held to it. */
        case BelowFloor = 'below_floor';

        /** The password is longer than the 72 bytes bcrypt reads. */
        case TooLong = 'too_long';

        /** The password holds a NUL, where bcrypt stops reading it. */
        case NulByte = 'nul_byte';

        /** The source of random bytes had none for the salt. */
        case Unsalted = 'unsalted';
    }

    /**
     * A hash that is not read or made: why. It names what is wrong and never the password or the
     * hash. Only the extension makes one. Where the extension carries `problem`, it explains itself as
     * the problem its caller sees.
     */
    final class PasswordError extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why the hash is not read or made. */
        public readonly PasswordReason $reason;

        private function __construct()
        {
        }

        public function reason(): PasswordReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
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
