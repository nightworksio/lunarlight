<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: what it seals, agrees and opens, and the push
// messages it codes. The stubs of `crypto` are a file for each part of it,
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
    use Random\Randomizer;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;

    /** Why what was asked of a key could not be done, by the name each has in every language. */
    enum Failure: string
    {
        /**
         * The key is of the right kind, and is refused: a point off its curve, a scalar that is zero
         * or not below its order, or a point of small order.
         */
        case Refused = 'refused';

        /** Nothing can be sealed here: the source of random bytes gave none. */
        case Unsealable = 'unsealable';

        /**
         * What was sealed cannot be opened: it was sealed under another key, for another purpose,
         * bound to other data or with another cipher, or changed since.
         */
        case Unsealed = 'unsealed';

        /** The value is longer than the form it is sealed in holds. */
        case TooLong = 'too_long';

        /** The coding asked for cannot be written: records of fewer than 18 bytes, or a key id past 255. */
        case Uncodable = 'uncodable';

        /** The key is not of the kind the algorithm takes. */
        case WrongKey = 'wrong_key';

        /** No signature of the algorithm is made or checked here: RSA over SHA-1 and ML-DSA are never made. */
        case Unsupported = 'unsupported';

        /** No public half of a key of its kind is given here, where {@see Failure::Refused} is one refused. */
        case UnsupportedKey = 'unsupported_key';

        /** The key could not be read from the secret it was handed in, as the {@see KeyError} it holds says. */
        case Unread = 'unread';
    }

    /**
     * Why what was asked of a key could not be done: the failure, and the name of the secret the key
     * was read from, where it has one. It holds nothing of the key or of what was sealed, so it may
     * be printed. Where the source of random bytes threw, what it threw is the throwable before it.
     * Only the extension makes one. Where the extension carries `problem`, it explains itself as the
     * problem its caller sees.
     */
    final class CryptoError extends RuntimeException implements Explain, Refusal
    {
        /** Why it could not be done. */
        public readonly Failure $reason;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        private function __construct()
        {
        }

        /** Why it could not be done. */
        public function reason(): Failure
        {
        }

        /** Why, in `snake_case`: the name of the failure, the same in every language. */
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

    /**
     * The cipher a value is sealed with, by the name its standard gives it, which
     * `Cipher::tryFrom()` finds in that case alone. A value opens with the one it was sealed with
     * alone.
     */
    enum Cipher: string
    {
        /** AES-256-GCM: the default, and the one a host with AES in its instructions seals fastest with. */
        case Aes256Gcm = 'AES-256-GCM';

        /** ChaCha20-Poly1305 of RFC 8439, for a host without AES in its instructions. */
        case ChaCha20Poly1305 = 'ChaCha20-Poly1305';
    }

    /**
     * What a value is sealed for: the purpose the key it is sealed under is derived for, the data it
     * is bound to, both of which must be the same again for it to open, and the cipher it is sealed
     * with. Bound data travels beside the sealed value, and is not in it.
     */
    final class Sealing
    {
        /** The purpose the key is derived for. */
        public readonly string $purpose;

        /** The data the value is bound to. */
        public readonly string $bound;

        /** The cipher it is sealed with. */
        public readonly Cipher $cipher;

        /**
         * A value sealed for `purpose`, such as `app/token/1`, bound to `bound`, with `cipher`,
         * AES-256-GCM where it is left out.
         */
        public function __construct(string $purpose, string $bound = '', ?Cipher $cipher = null)
        {
        }

        /** The same sealing, with `cipher`. */
        public function withCipher(Cipher $cipher): self
        {
        }

        /**
         * The info HKDF-SHA256 derives the sealing's key with: the purpose, and for
         * ChaCha20-Poly1305 a zero byte and the cipher's name.
         */
        public function info(): string
        {
        }
    }

    /**
     * How a body is coded in RFC 8188's `aes128gcm`: the size of each record and the key id its
     * header names, and the bounds of the coding and of Web Push's messages in it (RFC 8291).
     */
    final class Coding
    {
        /** The bytes of the salt a coded body starts with (RFC 8188, section 2.1). */
        public const int SALT_LENGTH = 16;

        /** The least record size RFC 8188 allows: one byte of content, the delimiter and the tag. */
        public const int FEWEST_RECORD_BYTES = 18;

        /** The record size a push message's header names. */
        public const int PUSH_RECORD_SIZE = 4096;

        /** The most bytes a push message and its padding may have together (RFC 8291, section 4). */
        public const int MOST_PUSH_BYTES = 3993;

        /** The bytes of each record, the last as long as it needs. */
        public readonly int $recordSize;

        /** The key id the header names. */
        public readonly string $keyId;

        /** Records of `record_size` bytes, under the key id `key_id`. Each is asked when a body is coded. */
        public function __construct(int $record_size, string $key_id = '')
        {
        }
    }

    /**
     * The header a coded body starts with, as RFC 8188's section 2.1 writes it, and the records after
     * it, whether they open or not. Only {@see Coded::read()} makes one.
     */
    final class Coded
    {
        /** The salt the body's keys are derived under. */
        public readonly string $salt;

        /** The record size and the key id the header names. */
        public readonly Coding $coding;

        /** The bytes after the header, the records. */
        public readonly string $records;

        private function __construct()
        {
        }

        /** The header of `sealed`, or null where it is cut short or names a record size below 18. */
        public static function read(string $sealed): ?self
        {
        }
    }

    /**
     * The public half of a sealed box's key pair, libsodium's `crypto_box_seal`: what is published so
     * that others can seal values for it.
     */
    final class BoxPublicKey
    {
        /** How many bytes a key is. */
        public const int LENGTH = 32;

        /** How many bytes a box is longer than the value it holds. */
        public const int SEAL_BYTES = 48;

        /**
         * The key whose 32 bytes are `bytes`.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public function __construct(#[SensitiveParameter] string $bytes)
        {
        }

        /** The key's 32 bytes. */
        public function bytes(): string
        {
        }

        /**
         * `plain` sealed in a box only the private half opens, under a key pair drawn for it from
         * `random`, PHP's own where it is left out.
         *
         * @throws CryptoError of {@see Failure::Refused} where the key is a point of small order, and
         *                     of {@see Failure::Unsealable} where the randomizer gives no bytes
         * @throws TypeError for a randomizer of another type
         */
        public function seal(#[SensitiveParameter] string $plain, ?Randomizer $random = null): string
        {
        }
    }

    /**
     * The private half of a sealed box's key pair. A dump shows its name and its redaction, it has no
     * string, it cannot be serialised, and its bytes leave only through
     * {@see BoxPrivateKey::exposeBytes()}.
     */
    final class BoxPrivateKey
    {
        /** How many bytes a key is. */
        public const int LENGTH = 32;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        /**
         * The key whose 32 bytes are `key`, named `name` where its configuration gives it one.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null)
        {
        }

        /**
         * The key whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public static function of(#[SensitiveParameter] Secret $secret): self
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** The key's bytes, for the code that opens with them and nothing else. */
        public function exposeBytes(): string
        {
        }

        /** The public half: what is published so that others can seal values for it. */
        public function public(): BoxPublicKey
        {
        }

        /**
         * What the box `sealed` holds, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed for another key, is
         *                     shorter than a box, or was changed since
         */
        public function open(#[SensitiveParameter] string $sealed): Secret
        {
        }

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The public half of a key pair a secret is agreed with: a point on P-256 with both of its
     * coordinates, as a browser hands out `p256dh`. Whether it is on the curve is asked where it is
     * used.
     */
    final class AgreementPublicKey
    {
        /** How many bytes a point is. */
        public const int LENGTH = 65;

        /**
         * The key whose point `bytes` writes.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 65 bytes, and of
         *                  {@see Reason::Unsupported} where they do not start with `0x04`
         */
        public function __construct(#[SensitiveParameter] string $bytes)
        {
        }

        /**
         * The key whose point `text` writes in base64url without padding, as `p256dh` is written.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and as the
         *                  constructor refuses
         */
        public static function fromBase64url(#[SensitiveParameter] string $text): self
        {
        }

        /** The point's 65 bytes. */
        public function bytes(): string
        {
        }

        /** The point in base64url without padding. */
        public function base64url(): string
        {
        }
    }

    /**
     * The private half of a key pair a secret is agreed with: a scalar on P-256, its 32 bytes
     * big-endian. A dump shows its name and its redaction, it has no string, it cannot be serialised,
     * and its bytes leave only through {@see AgreementPrivateKey::exposeBytes()}.
     */
    final class AgreementPrivateKey
    {
        /** How many bytes a scalar is. */
        public const int LENGTH = 32;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        /**
         * The key whose scalar is `key`, named `name` where its configuration gives it one.
         *
         * @throws KeyError of {@see Reason::Invalid} where it is not 32 bytes
         */
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null)
        {
        }

        /**
         * The key whose scalar is `secret`'s bytes, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public static function of(#[SensitiveParameter] Secret $secret): self
        {
        }

        /**
         * The key whose scalar `secret` writes in base64url without padding, named after it.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and of
         *                  {@see Reason::Invalid} where it is not 32 bytes
         */
        public static function fromBase64url(#[SensitiveParameter] Secret $secret): self
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** The scalar's bytes, for the code that agrees or opens with them and nothing else. */
        public function exposeBytes(): string
        {
        }

        /**
         * The public half: what is handed out so that others can agree a secret with it.
         *
         * @throws CryptoError of {@see Failure::Refused} where the scalar is zero or not below the
         *                     curve's order
         */
        public function public(): AgreementPublicKey
        {
        }

        /**
         * The secret the key agrees with `with`: the `x` coordinate of the point they make together,
         * 32 bytes, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Refused} where `with` is not on the curve, or the
         *                     scalar is not one of the curve's
         */
        public function agree(AgreementPublicKey $with): Secret
        {
        }

        /**
         * What the push message `sealed` holds, for the browser whose private key this is and whose
         * `auth` secret is `auth`, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed for another browser,
         *                     changed since, or is not a coded body, and of {@see Failure::Refused}
         *                     where the scalar is not one of the curve's
         */
        public function openPush(AuthSecret $auth, #[SensitiveParameter] string $sealed): Secret
        {
        }

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The secret a browser makes for one push subscription and hands out as `auth` (RFC 8291,
     * section 3.2). A dump shows its name and its redaction, it has no string, it cannot be
     * serialised, and its bytes leave only through {@see AuthSecret::exposeBytes()}.
     */
    final class AuthSecret
    {
        /** How many bytes an authentication secret is. */
        public const int LENGTH = 16;

        /** The name of the secret it was read from, or null where it has none. */
        public readonly ?string $name;

        /**
         * The secret whose bytes are `secret`, named `name` where its configuration gives it one.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 16 bytes
         */
        public function __construct(#[SensitiveParameter] string $secret, ?string $name = null)
        {
        }

        /**
         * The secret whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 16 bytes
         */
        public static function of(#[SensitiveParameter] Secret $secret): self
        {
        }

        /**
         * The secret `secret` writes in base64url without padding, as a browser hands out `auth`.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and of
         *                  {@see Reason::Invalid} where it is not 16 bytes
         */
        public static function fromBase64url(#[SensitiveParameter] Secret $secret): self
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** Its bytes, for the code that seals or opens with them and nothing else. */
        public function exposeBytes(): string
        {
        }

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * What a sender is handed of a push subscription to seal messages for it: the browser's public
     * key and its `auth` secret, which is reached through {@see Subscription::auth()} alone.
     */
    final class Subscription
    {
        /** The browser's public key. */
        public readonly AgreementPublicKey $public;

        /** The subscription of the browser whose key is `public` and whose `auth` secret is `auth`. */
        public function __construct(AgreementPublicKey $public, #[SensitiveParameter] AuthSecret $auth)
        {
        }

        /**
         * The subscription a browser's `p256dh` and `auth` write, each in base64url without padding,
         * as the Push API hands them out.
         *
         * @throws KeyError as either refuses, the key first
         */
        public static function fromBase64url(
            #[SensitiveParameter]
            string $p256dh,
            #[SensitiveParameter]
            Secret $auth,
        ): self {
        }

        /** The browser's `auth` secret, which shows nothing of itself. */
        public function auth(): AuthSecret
        {
        }

        /**
         * `plain` sealed as a push message for the browser, followed by `padding` zero bytes: one
         * record under the keys a key pair drawn for it from `random`, PHP's own where it is left
         * out, agrees with the browser's, then its salt.
         *
         * @throws CryptoError of {@see Failure::TooLong} where `plain` and `padding` are more than
         *                     {@see Coding::MOST_PUSH_BYTES} together, or `padding` is below zero; of
         *                     {@see Failure::Refused} where the browser's key is not on the curve;
         *                     of {@see Failure::Unsealable} where the randomizer gives no bytes or
         *                     four draws give no scalar
         * @throws TypeError for a randomizer of another type
         */
        public function seal(
            #[SensitiveParameter]
            string $plain,
            int $padding = 0,
            ?Randomizer $random = null,
        ): string {
        }

        /**
         * What a dump shows of it: the browser's key in base64url, and its `auth` secret's redaction.
         *
         * @return array{public: string, auth: string}
         */
        public function __debugInfo(): array
        {
        }
    }
}
