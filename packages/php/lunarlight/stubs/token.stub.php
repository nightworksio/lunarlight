<?php

// The classes ext-lunarlight registers for `token`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Token\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Token {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Crypto\Failure;
    use Lunarlight\Crypto\PrivateKey;
    use Lunarlight\Crypto\PublicKey;
    use Lunarlight\Crypto\SharedKey;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use Random\Randomizer;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /**
     * Why a token or a code is refused, or could not be made, by the name each has in every
     * language. The first ten are refusals of a presented token.
     */
    enum Reason: string
    {
        /**
         * The token is not written as a token is, or, once its signature holds, a claim of it is
         * not there or outside its bounds.
         */
        case Malformed = 'malformed';

        /** The token names a key that is not held, or names none. */
        case UnknownKey = 'unknown_key';

        /** The token asks to be checked otherwise than its key is. */
        case WrongAlgorithm = 'wrong_algorithm';

        /** The token's signature is not its key's. */
        case BadSignature = 'bad_signature';

        /** The token was made for another purpose. */
        case WrongPurpose = 'wrong_purpose';

        /** The token was made by another issuer, or does not say which. */
        case WrongIssuer = 'wrong_issuer';

        /** The token is for another audience, or does not say for which. */
        case WrongAudience = 'wrong_audience';

        /** The token is not valid yet. */
        case NotYetValid = 'not_yet_valid';

        /** The token has expired. */
        case Expired = 'expired';

        /** The token was used before. */
        case AlreadyUsed = 'already_used';

        /** A key id is not 1 to 64 letters, digits, `-` and `_`, or names two keys. */
        case BadKeyId = 'bad_key_id';

        /** A shared key is shorter than {@see Keys::FEWEST_KEY_BYTES}. */
        case WeakKey = 'weak_key';

        /** The key is not an Ed25519 key. */
        case WrongKey = 'wrong_key';

        /**
         * The purpose is not 1 to 64 letters, digits, `-` and `_`, or is a standard type of JWT.
         */
        case BadPurpose = 'bad_purpose';

        /** A token lasts from a second to {@see Mint::MOST_LIFE} seconds. */
        case BadLasts = 'bad_lasts';

        /** The subject is empty, or longer than {@see Mint::MOST_SUBJECT_BYTES}. */
        case BadSubject = 'bad_subject';

        /** The issuer is empty, or as long. */
        case BadIssuer = 'bad_issuer';

        /** The audience is empty, or as long. */
        case BadAudience = 'bad_audience';

        /** The clock reads a time no token is written at. */
        case BadTime = 'bad_time';

        /**
         * A kept hash is not `sha256:` and 64 lowercase hex digits, or, read by `Hash::readHex()`, not
         * those digits alone.
         */
        case BadHash = 'bad_hash';

        /** The codes are asked to have fewer or more digits than codes have. */
        case BadDigits = 'bad_digits';

        /** The code is not as many ASCII digits as the codes have. */
        case BadCode = 'bad_code';

        /** A kept code is not `hmac-sha256:` and 64 lowercase hex digits. */
        case BadKept = 'bad_kept';

        /** A TOTP secret is not base32 of 16 to 64 bytes. */
        case BadSecret = 'bad_secret';

        /** A TOTP step is not a whole number from 0 to {@see Totp::MOST_STEP}. */
        case BadStep = 'bad_step';

        /** An authenticator app's issuer or account is empty, too long, or holds a `:`. */
        case BadLabel = 'bad_label';

        /** The key could not sign or check the token, as `$failure` says. */
        case Crypto = 'crypto';

        /** No random bytes could be drawn. */
        case Unrandom = 'unrandom';
    }

    /**
     * Why a token or a code is refused, or could not be made. Where the source of random bytes
     * threw, what it threw is the throwable before it.
     */
    final class TokenError extends RuntimeException implements Explain, Refusal
    {
        /** What went wrong. */
        public readonly Reason $reason;

        /**
         * Whether it refuses what was presented, which its holder is told of, rather than the
         * application's own input or a key, which is the application's to mend.
         */
        public readonly bool $refused;

        /** Why the key could not sign or check, where that is what went wrong. */
        public readonly ?Failure $failure;

        private function __construct()
        {
        }

        /** What went wrong. */
        public function reason(): Reason
        {
        }

        /** What went wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(\Lunarlight\Problem\Code $code): Problem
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
     * A token, which opens what it was made for to whoever holds it. It leaves through `expose()`
     * alone, into the link or the cookie it is sent in; its owner keeps its `Hash`.
     */
    final class Token
    {
        /** The random bytes of a token `random()` makes. */
        public const int RANDOM_BYTES = 32;

        /** The hash its owner keeps in its place. */
        public readonly Hash $hash;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * A token of {@see Token::RANDOM_BYTES} random bytes and nothing else, in base64url, drawn
         * from `random`, a `Random\Randomizer`, or from `random_bytes()` where it is left out: one
         * that carries no claim, such as an API token, found by its hash.
         *
         * @throws TokenError where there were no bytes to draw
         * @throws TypeError for a randomizer of another type
         */
        public static function random(?Randomizer $random = null): self
        {
        }

        /** The token, to write into the link or the cookie it is sent in. */
        public function expose(): string
        {
        }
    }

    /**
     * What a token is made for: a purpose, how long it lasts, and a subject, an issuer and an
     * audience where it carries them. Whoever holds the token can read them, so none of them is a
     * secret.
     */
    final class Mint
    {
        /** The most seconds a token lasts: 400 days. */
        public const int MOST_LIFE = 34_560_000;

        /** The most bytes of a subject, an issuer or an audience. */
        public const int MOST_SUBJECT_BYTES = 128;

        /** What it is for. */
        public readonly string $purpose;

        /** How many seconds it lasts. */
        public readonly int $lasts;

        /** Who or what it is about. */
        public readonly ?string $subject;

        /** Who makes it. */
        public readonly ?string $issuer;

        /** Whom it is for. */
        public readonly ?string $audience;

        /**
         * A token for `purpose` that lasts `lasts` seconds from when it is made, about `subject`,
         * made by `issuer` and for `audience` alone, each where it is given. What a token cannot
         * carry is refused when it is made.
         */
        public function __construct(
            string $purpose,
            int $lasts,
            ?string $subject = null,
            ?string $issuer = null,
            ?string $audience = null,
        ) {
        }
    }

    /** A token that was made, with what its owner keeps of it. */
    final class Minted
    {
        /** What its issuer keeps in its place. */
        public readonly Hash $hash;

        /** When it was issued, to the second. */
        public readonly DateTimeImmutable $issued;

        /** When it expires. */
        public readonly DateTimeImmutable $expires;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The token, which goes to its holder and is kept by no one else. */
        public function token(): Token
        {
        }
    }

    /**
     * A token as its owner keeps it: its SHA-256, `sha256:` and 64 lowercase hex digits. It opens
     * nothing, so it is written as it is.
     */
    final class Hash implements Stringable
    {
        /** Its 64 hex digits, without the prefix. */
        public readonly string $hex;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The hash of `token`, the SHA-256 of its bytes.
         *
         * @throws ValueError where `token` is not UTF-8
         */
        public static function of(#[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * The hash `written` names, as it is written when it is a string.
         *
         * @throws TokenError where it is not `sha256:` and 64 lowercase hex digits
         */
        public static function read(string $written): self
        {
        }

        /**
         * The hash whose digits alone are `hex`, as the property `hex` is: for a store that keeps the
         * SHA-256 of a token and no name of what worked it out. Its caller vouches that they are a
         * SHA-256.
         *
         * @throws TokenError where it is not 64 lowercase hex digits
         */
        public static function readHex(string $hex): self
        {
        }

        /**
         * The first of `hashes`, a list of `Hash`, that holds `token`, or nothing where none does:
         * a token read against the old and the new hash while it is replaced.
         *
         * @param array<array-key, Hash> $hashes
         * @throws TypeError where one of them is no `Hash`
         * @throws ValueError where `token` is not UTF-8
         */
        public static function among(array $hashes, #[SensitiveParameter] Secret $token): ?Hash
        {
        }

        /**
         * Whether `token` is the token it is the hash of, compared whatever the first difference.
         *
         * @throws ValueError where `token` is not UTF-8
         */
        public function holds(#[SensitiveParameter] Secret $token): bool
        {
        }

        /** Whether `other` is the same hash. */
        public function equals(Hash $other): bool
        {
        }

        /** `sha256:` and its hex digits. */
        public function __toString(): string
        {
        }
    }

    /**
     * The one key new tokens are signed with, under its id. A key is rotated by signing with a new
     * one under a new id while `Keys` still holds the old one.
     */
    final class Signing
    {
        /** The id its tokens carry. */
        public readonly string $id;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * Tokens signed with HMAC-SHA-256 under `key`, named `id`.
         *
         * @throws TokenError where `id` is no name a token carries, or `key` is shorter than
         *                    {@see Keys::FEWEST_KEY_BYTES}
         */
        public static function hmac(string $id, #[SensitiveParameter] SharedKey $key): self
        {
        }

        /**
         * Tokens signed with Ed25519 by `key`, named `id`. Whoever reads them holds its public half
         * under the same id.
         *
         * @throws TokenError where `id` is no name a token carries, or `key` is not an Ed25519 key
         */
        public static function ed25519(string $id, #[SensitiveParameter] PrivateKey $key): self
        {
        }

        /**
         * A token as `mint` asks, issued at the second `clock` tells, and numbered by bytes drawn
         * from `random`, a `Random\Randomizer`.
         *
         * @throws TokenError where `mint` is outside what a token carries, there were no bytes to
         *                    draw or the key does not sign
         * @throws TypeError for a clock or a randomizer of another type
         */
        public function mint(Mint $mint, ?Randomizer $random = null, Clock|ClockInterface|null $clock = null): Minted
        {
        }
    }

    /**
     * Every key a token is read under, each by its id. A token is read under the key it names
     * alone, by the algorithm that key is for.
     */
    final class Keys
    {
        /** The fewest bytes of a shared key a token is signed with. */
        public const int FEWEST_KEY_BYTES = 32;

        /** How many keys there are. */
        public readonly int $size;

        /** No keys, which read no token. */
        public function __construct()
        {
        }

        /**
         * These keys, and tokens signed with HMAC-SHA-256 under `key`, named `id`.
         *
         * @throws TokenError where `id` is no name a token carries or names a key already held, or
         *                    `key` is shorter than {@see Keys::FEWEST_KEY_BYTES}
         */
        public function hmac(string $id, #[SensitiveParameter] SharedKey $key): self
        {
        }

        /**
         * These keys, and tokens signed with Ed25519 by the private half of `key`, named `id`.
         *
         * @throws TokenError where `id` is no name a token carries or names a key already held, or
         *                    `key` is not an Ed25519 key
         */
        public function ed25519(string $id, PublicKey $key): self
        {
        }

        /**
         * The ids of the keys, in the order they were added.
         *
         * @return list<string>
         */
        public function ids(): array
        {
        }

        /**
         * The claims of `presented`, where it is a token for what `expect` says, signed under one
         * of these keys, at the time `clock` tells.
         *
         * @throws TokenError where it is not, or what is expected is nothing a token carries
         * @throws TypeError for a clock of another type
         * @throws ValueError where `presented` is not UTF-8
         */
        public function read(
            #[SensitiveParameter]
            Secret $presented,
            Expect $expect,
            Clock|ClockInterface|null $clock = null,
        ): Claims {
        }
    }

    /**
     * What a presented token has to be: for a purpose, within a leeway of its times, and from an
     * issuer and for an audience where they are named.
     */
    final class Expect
    {
        /**
         * The seconds the clock of whoever made a token may be off by, where nothing else is asked.
         */
        public const int LEEWAY = 60;

        /** What it is for. */
        public readonly string $purpose;

        /** The seconds its times are read with. */
        public readonly int $leeway;

        /** Who made it. */
        public readonly ?string $issuer;

        /** Who reads it. */
        public readonly ?string $audience;

        /**
         * A token for `purpose`, its times read with `leeway` seconds, {@see Expect::LEEWAY} where
         * it is left out, made by `issuer` where it is named, and for `audience`: where none is
         * named, a token that says whom it is for is refused.
         *
         * @throws ValueError where `leeway` is below zero
         */
        public function __construct(
            string $purpose,
            ?int $leeway = null,
            ?string $issuer = null,
            ?string $audience = null,
        ) {
        }
    }

    /** What a token that holds claims. */
    final class Claims
    {
        /** The id of the key it was signed under. */
        public readonly string $keyId;

        /** What it is for. */
        public readonly string $purpose;

        /** When it was issued. */
        public readonly DateTimeImmutable $issued;

        /** When it expires, without the leeway. */
        public readonly DateTimeImmutable $expires;

        /** The subject it carries, where it carries one. */
        public readonly ?string $subject;

        /** Who it says made it, where it says. */
        public readonly ?string $issuer;

        /** The hash of the token, by which its issuer finds what it kept of it. */
        public readonly Hash $hash;

        /** What the application's store is asked, for a token that is used once. */
        public readonly Spend $spend;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The same claims, where `written` says that the store took `$spend` as the first to write
         * it.
         *
         * @throws TokenError where it did not: the token was used before
         */
        public function once(bool $written): self
        {
        }
    }

    /**
     * What a token used once asks of the application's store: to write `$hash` where nothing is
     * written yet, in one step, and to keep it until `$until`. One step is an insert a unique key
     * refuses; a read and then a write lets two that arrive together both succeed.
     */
    final class Spend
    {
        /** The key the store writes. */
        public readonly Hash $hash;

        /** Until when the store keeps it: the token's expiry and the leeway it was read with. */
        public readonly DateTimeImmutable $until;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /**
     * A code, which lets whoever types it in. It leaves through `expose()` alone, into the mail it
     * is sent in.
     */
    final class Code
    {
        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The code's digits, to write into the mail it is sent in. */
        public function expose(): string
        {
        }
    }

    /**
     * What an application keeps of a code: an HMAC of it, its purpose and its subject,
     * `hmac-sha256:` and 64 lowercase hex digits. It opens nothing without the key, so it is
     * written as it is.
     */
    final class KeptCode implements Stringable
    {
        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The kept code `written` names, as it is written when it is a string.
         *
         * @throws TokenError where it is not `hmac-sha256:` and 64 lowercase hex digits
         */
        public static function read(string $written): self
        {
        }

        /** Whether `other` keeps the same code. */
        public function equals(KeptCode $other): bool
        {
        }

        /** `hmac-sha256:` and its hex digits. */
        public function __toString(): string
        {
        }
    }

    /** A code that was minted, with what the application keeps of it. */
    final class MintedCode
    {
        /** What the application keeps in its place. */
        public readonly KeptCode $kept;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The code, which goes to its holder and is kept by no one else. */
        public function code(): Code
        {
        }
    }

    /**
     * The codes an application mints and checks under one key, which signs no tokens too. The
     * caller keeps a code for minutes, takes it out as it is held, and counts the tries per purpose
     * and subject, as nothing here keeps a store.
     */
    final class Codes
    {
        /** The digits of a code unless the caller asks for more, and the fewest it has. */
        public const int DIGITS = 6;

        /** The most digits a code has. */
        public const int MOST_DIGITS = 10;

        /** How many digits a code has. */
        public readonly int $length;

        /**
         * Codes of {@see Codes::DIGITS} digits, kept under `key`.
         *
         * @throws TokenError where `key` is shorter than {@see Keys::FEWEST_KEY_BYTES}
         */
        public function __construct(#[SensitiveParameter] SharedKey $key)
        {
        }

        /**
         * The same codes, of `digits` digits.
         *
         * @throws TokenError where `digits` is fewer than {@see Codes::DIGITS} or more than
         *                    {@see Codes::MOST_DIGITS}
         */
        public function digits(int $digits): self
        {
        }

        /**
         * A code for `purpose` and `subject`, its digits drawn from `random`, a
         * `Random\Randomizer`, or from `random_bytes()` where it is left out.
         *
         * @throws TokenError where the purpose or the subject is outside its bounds or there were
         *                    no bytes to draw
         * @throws TypeError for a randomizer of another type
         */
        public function mint(string $purpose, string $subject, ?Randomizer $random = null): MintedCode
        {
        }

        /**
         * What is kept of `code`, for `purpose` and `subject`.
         *
         * @throws TokenError where the purpose or the subject is outside its bounds, or `code` is
         *                    not as many ASCII digits as these codes have
         * @throws ValueError where `code` is not UTF-8
         */
        public function kept(string $purpose, string $subject, #[SensitiveParameter] Secret $code): KeptCode
        {
        }

        /**
         * Whether `presented` is the code `kept` keeps for `purpose` and `subject`. What is no code
         * holds nothing, and is no error: it is what a person typed.
         *
         * @throws TokenError where the purpose or the subject is outside its bounds
         * @throws ValueError where `presented` is not UTF-8
         */
        public function holds(
            KeptCode $kept,
            string $purpose,
            string $subject,
            #[SensitiveParameter]
            Secret $presented,
        ): bool {
        }
    }

    /**
     * A secret shared with an authenticator app, and the digits of its codes. The secret leaves
     * through `base32()` and `uri()` alone, where the application shows it once.
     */
    final class Totp
    {
        /** The seconds of a step, after which the code changes. */
        public const int STEP = 30;

        /** The steps either side of the one it is whose code also holds. */
        public const int WINDOW = 1;

        /** The digits of a code unless the caller asks for more. */
        public const int DIGITS = 6;

        /** The most digits a code has. */
        public const int MOST_DIGITS = 8;

        /** The bytes of a secret `draw()` makes. */
        public const int SECRET_BYTES = 20;

        /** The last step a code is worked out at or taken after. */
        public const int MOST_STEP = 9_007_199_254_740_991;

        /** How many digits a code has. */
        public readonly int $length;

        /**
         * The codes of `secret`, of {@see Totp::DIGITS} digits.
         *
         * @throws TokenError where `secret` is fewer than 16 or more than 64 bytes
         */
        public function __construct(#[SensitiveParameter] Secret $secret)
        {
        }

        /**
         * A new secret of {@see Totp::SECRET_BYTES} bytes, drawn from `random`, a
         * `Random\Randomizer`, or from `random_bytes()` where it is left out.
         *
         * @throws TokenError where there were no bytes to draw
         * @throws TypeError for a randomizer of another type
         */
        public static function draw(?Randomizer $random = null): self
        {
        }

        /**
         * The secret `text` writes in base32, in either case and with spaces, as an app's setup
         * shows it or a person types it.
         *
         * @throws TokenError where it is no base32 of 16 to 64 bytes
         */
        public static function fromBase32(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The step `at`, a `DateTimeInterface`, falls in, or nothing before 1970.
         *
         * @throws TypeError where `at` is no date
         */
        public static function stepOf(DateTimeInterface $at): ?int
        {
        }

        /**
         * The same secret, its codes of `digits` digits.
         *
         * @throws TokenError where `digits` is fewer than {@see Totp::DIGITS} or more than
         *                    {@see Totp::MOST_DIGITS}
         */
        public function digits(int $digits): self
        {
        }

        /** The secret in base32, for a person to type where their app reads no `uri()`. */
        public function base32(): Secret
        {
        }

        /**
         * The `otpauth://` address an authenticator app reads the secret from, most often as a QR
         * code: the application's name `issuer`, and `account`, what its holder knows it by. It
         * holds the secret, so it is never sent to another service to be drawn.
         *
         * @throws TokenError where either is empty, longer than {@see Mint::MOST_SUBJECT_BYTES}, or
         *                    holds a `:`
         */
        public function uri(string $issuer, string $account): Secret
        {
        }

        /**
         * The code of `step`.
         *
         * @throws TokenError where `step` is below zero or past {@see Totp::MOST_STEP}
         */
        public function code(int $step): Code
        {
        }

        /**
         * The step `presented` holds at, at the time `clock` tells, or nothing where it holds at
         * none. `after` is the last step the application took for this secret, so a code is taken
         * once.
         *
         * @throws TokenError where `after` is below zero or past {@see Totp::MOST_STEP}
         * @throws TypeError for a clock of another type
         * @throws ValueError where `presented` is not UTF-8
         */
        public function check(
            #[SensitiveParameter]
            Secret $presented,
            ?int $after = null,
            Clock|ClockInterface|null $clock = null,
        ): ?int {
        }
    }
}
