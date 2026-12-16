<?php

// The classes ext-lunarlight registers for `crypto`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Crypto\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Secret\Secret;
    use Random\Randomizer;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /**
     * A hash of FIPS 180-4, by the name FIPS 180-4 and Web Crypto give it, which `Hash::tryFrom()`
     * finds in that case alone. SHA-1 is among them for the formats that name it where nobody
     * chooses what is hashed; a digest of what an attacker may choose is taken with SHA-256 or
     * longer.
     */
    enum Hash: string
    {
        /** SHA-1, of 20 bytes. */
        case Sha1 = 'SHA-1';

        /** SHA-256, of 32 bytes. */
        case Sha256 = 'SHA-256';

        /** SHA-384, of 48 bytes. */
        case Sha384 = 'SHA-384';

        /** SHA-512, of 64 bytes. */
        case Sha512 = 'SHA-512';

        /** How many bytes its digest is. */
        public function length(): int {}

        /** The digest of `bytes` by it, as many bytes as its {@see Hash::length()}. */
        public function digest(#[SensitiveParameter] string $bytes): string {}
    }

    /**
     * How each part of a digest is framed, so that no two lists of parts are the same bytes. A
     * digest that is kept cannot change, so the framing is the caller's to name.
     */
    enum Framing: string
    {
        /** The length in decimal with no leading zero, `:`, the bytes and `,`. */
        case Netstring = 'netstring';

        /** The length as an unsigned 64-bit integer, least significant byte first, then the bytes. */
        case LittleEndian = 'little_endian';

        /** The length as an unsigned 64-bit integer, most significant byte first, then the bytes. */
        case BigEndian = 'big_endian';
    }

    /**
     * One SHA-256 of a domain tag and a list of parts, each framed as its {@see Framing} says. A part
     * may be someone's address or another's identifier, so nothing of the parts is shown.
     */
    final class Parts
    {
        /** How each part is framed. */
        public readonly Framing $framing;

        /**
         * A digest under `tag`, which names what is digested and the version of how, such as
         * `app/fingerprint/1`, and is framed as the first part.
         */
        public function __construct(Framing $framing, string $tag) {}

        /**
         * A digest of the parts alone, under no tag: only for a program that keeps digests it took
         * before it named a tag.
         */
        public static function untagged(Framing $framing): self {}

        /** Adds `part`, its bytes as they are, after those before it, and answers the same parts. */
        public function part(#[SensitiveParameter] string $part): self {}

        /** The SHA-256 of the tag and the parts added so far. More parts may be added after it. */
        public function digest(): Digest {}
    }

    /**
     * A SHA-256, of a tag and its parts as {@see Parts} framed them or of bytes as they are, written
     * as hex whole or half, and read as a bucket with no modulo bias. Only the extension makes one.
     */
    final class Digest implements Stringable
    {
        /** How many bytes a digest is. */
        public const int LENGTH = 32;

        private function __construct() {}

        /** The SHA-256 of `bytes` as they are, with no tag and no framing. */
        public static function of(#[SensitiveParameter] string $bytes): self {}

        /**
         * The digest whose 32 bytes are `bytes`, such as one kept as bytes.
         *
         * @throws ValueError where they are not 32 bytes
         */
        public static function fromBytes(string $bytes): self {}

        /** The digest's 32 bytes. */
        public function bytes(): string {}

        /** The digest as 64 lower-case hexadecimal digits. */
        public function hex(): string {}

        /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@see hex()}. */
        public function halfHex(): string {}

        /**
         * The digest read as a number from 0 to `count` - 1 with no bias: its eight 32-bit words,
         * most significant byte first, and the first below the largest multiple of `count` within
         * 2^32, by its remainder; where none is, the words of the SHA-256 of its bytes, and so on.
         *
         * @throws ValueError where `count` is not from 1 to 4,294,967,295
         */
        public function bucket(int $count): int {}

        /** The digest as 64 lower-case hexadecimal digits, as {@see hex()}. */
        public function __toString(): string {}
    }

    /**
     * A subject's stable bucket in an experiment, and whether a percentage rollout reaches it: the
     * same for the same names every time, in every language.
     */
    final class Bucket
    {
        private function __construct() {}

        /**
         * The bucket of `subject` in `experiment`, from 0 to `count` - 1, each as likely as every
         * other.
         *
         * @throws ValueError where `count` is not from 1 to 4,294,967,295
         */
        public static function of(string $experiment, #[SensitiveParameter] string $subject, int $count): int {}

        /**
         * Whether `subject` is among the `percent` of subjects the rollout `name` reaches: none at 0,
         * every one at 100 and above.
         *
         * @throws ValueError where `percent` is below 0
         */
        public static function rollout(string $name, #[SensitiveParameter] string $subject, int $percent): bool {}
    }

    /**
     * Bytes written and read as a JWS, Web Authentication and a key's PEM write them. Each reader
     * takes a text in the one spelling an encoder writes and refuses every other, so no value is
     * taken under two.
     */
    final class Encoding
    {
        private function __construct() {}

        /** `bytes` in standard base64, padded. */
        public static function base64(#[SensitiveParameter] string $bytes): string {}

        /**
         * The bytes `text` writes in standard base64, padded, with no other character and no bit set
         * past the last byte, or null where it is not written so.
         */
        public static function fromBase64(#[SensitiveParameter] string $text): ?string {}

        /** `bytes` in base64url without padding, as a JWS writes them. */
        public static function base64url(#[SensitiveParameter] string $bytes): string {}

        /** The bytes `text` writes in base64url without padding, or null where it is not written so. */
        public static function fromBase64url(#[SensitiveParameter] string $text): ?string {}

        /** `bytes` in lower-case hexadecimal. */
        public static function hex(#[SensitiveParameter] string $bytes): string {}

        /**
         * The bytes `text` writes as an even number of hexadecimal digits in either case and nothing
         * else, or null where it is not.
         */
        public static function fromHex(#[SensitiveParameter] string $text): ?string {}

        /** Whether every character of `text` is a hexadecimal digit in lower case, an empty text among them. */
        public static function isLowerHex(string $text): bool {}
    }

    /** Why a key could not be read, by the name each has in every language. */
    enum Reason: string
    {
        /** The text is not one PEM block with a label the reader takes. */
        case Armour = 'armour';

        /** The bytes are not DER of the structure the key is written in, or a member of a JWK is not base64url. */
        case Encoding = 'encoding';

        /** The text is not a JWK, or a JWK set: not a JSON object, or without a member its key type needs. */
        case Json = 'json';

        /** The key is of an algorithm, a curve or a type that is not read. */
        case Unsupported = 'unsupported';

        /** The key is written correctly and cannot be a key: a value of the wrong length, an empty secret. */
        case Invalid = 'invalid';

        /** The text, a JWK set or the key in it is larger than is read. */
        case TooLarge = 'too_large';
    }

    /**
     * A key that could not be read: why, and the name of the secret it was read from, where it has
     * one. It holds nothing of the key, so it may be printed. Only the extension makes one. Where the
     * extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class KeyError extends InvalidArgumentException implements Explain
    {
        /** Why the key could not be read. */
        public readonly Reason $reason;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        private function __construct() {}

        /** Why the key could not be read. */
        public function reason(): Reason {}

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        /** This refusal, explained as the problem `code`, with its message as the detail. */
        public function explain(Code $code): Problem {}
    }

    /**
     * A secret both sides hold: what an HMAC is keyed with, a value is sealed under and a body is
     * coded under. A dump shows its redaction, it has no string, it cannot be serialised, and its
     * bytes leave only through {@see SharedKey::exposeBytes()}.
     */
    final class SharedKey
    {
        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        /**
         * The key whose bytes are `key`, named `name` where its configuration gives it one.
         *
         * @throws KeyError of {@see Reason::Invalid} where `key` is empty
         */
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null) {}

        /**
         * The key whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where the secret is empty
         */
        public static function of(Secret $secret): self {}

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string {}

        /** The key's bytes, for the code that signs with them and nothing else. */
        public function exposeBytes(): string {}

        /** The HMAC of `message` under the key, over `hash`: as many bytes as the hash's digest. */
        public function hmac(Hash $hash, #[SensitiveParameter] string $message): string {}

        /**
         * Whether `tag` is the HMAC of `message` under the key over `hash`, compared in time that
         * says nothing of where the two differ.
         */
        public function hmacHolds(
            Hash $hash,
            #[SensitiveParameter]
            string $message,
            #[SensitiveParameter]
            string $tag,
        ): bool {}

        /**
         * `plain` sealed under the key as `sealing` says: a nonce drawn for it from `random`, PHP's
         * own where it is left out, then the ciphertext and the tag, under the key HKDF-SHA256
         * derives for the sealing's purpose and cipher, bound to its data. It opens with
         * {@see SharedKey::open()} in every language.
         *
         * @throws CryptoError of {@see Failure::Unsealable} where the randomizer gives no bytes, with
         *                     what it threw before it
         * @throws TypeError for a randomizer of another type
         */
        public function seal(
            Sealing $sealing,
            #[SensitiveParameter]
            string $plain,
            ?Randomizer $random = null,
        ): string {}

        /**
         * What `sealed` holds, sealed under the key as `sealing` says, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed under another key, for
         *                     another purpose, bound to other data, with another cipher, or
         *                     changed since
         */
        public function open(Sealing $sealing, #[SensitiveParameter] string $sealed): Secret {}

        /**
         * `plain` coded under the key, the keying material, in RFC 8188's `aes128gcm` as `coding`
         * says, with a salt drawn for it from `random`, PHP's own where it is left out.
         *
         * @throws CryptoError of {@see Failure::Uncodable} for a record size below
         *                     {@see Coding::FEWEST_RECORD_BYTES} or past four bytes, or a key id past
         *                     255 bytes, asked before anything is drawn; of
         *                     {@see Failure::Unsealable} where the randomizer gives no bytes
         * @throws TypeError for a randomizer of another type
         */
        public function sealCoded(
            Coding $coding,
            #[SensitiveParameter]
            string $plain,
            ?Randomizer $random = null,
        ): string {}

        /**
         * What the coded body `sealed` holds under the key, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was coded under other keying
         *                     material, changed since, cut short, or is not a coded body
         */
        public function openCoded(#[SensitiveParameter] string $sealed): Secret {}

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array {}
    }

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
    }

    /**
     * Why what was asked of a key could not be done: the failure, and the name of the secret the key
     * was read from, where it has one. It holds nothing of the key or of what was sealed, so it may
     * be printed. Where the source of random bytes threw, what it threw is the throwable before it.
     * Only the extension makes one. Where the extension carries `problem`, it explains itself as the
     * problem its caller sees.
     */
    final class CryptoError extends RuntimeException implements Explain
    {
        /** Why it could not be done. */
        public readonly Failure $failure;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        private function __construct() {}

        /** Why it could not be done. */
        public function failure(): Failure {}

        /** Why, in `snake_case`: the name of the failure, the same in every language. */
        public function kind(): string {}

        /** This refusal, explained as the problem `code`, with its message as the detail. */
        public function explain(Code $code): Problem {}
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
        public function __construct(string $purpose, string $bound = '', ?Cipher $cipher = null) {}

        /** The same sealing, with `cipher`. */
        public function withCipher(Cipher $cipher): self {}

        /**
         * The info HKDF-SHA256 derives the sealing's key with: the purpose, and for
         * ChaCha20-Poly1305 a zero byte and the cipher's name.
         */
        public function info(): string {}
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
        public function __construct(int $record_size, string $key_id = '') {}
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

        private function __construct() {}

        /** The header of `sealed`, or null where it is cut short or names a record size below 18. */
        public static function read(string $sealed): ?self {}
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
        public function __construct(#[SensitiveParameter] string $bytes) {}

        /** The key's 32 bytes. */
        public function bytes(): string {}

        /**
         * `plain` sealed in a box only the private half opens, under a key pair drawn for it from
         * `random`, PHP's own where it is left out.
         *
         * @throws CryptoError of {@see Failure::Refused} where the key is a point of small order, and
         *                     of {@see Failure::Unsealable} where the randomizer gives no bytes
         * @throws TypeError for a randomizer of another type
         */
        public function seal(#[SensitiveParameter] string $plain, ?Randomizer $random = null): string {}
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
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null) {}

        /**
         * The key whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public static function of(Secret $secret): self {}

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string {}

        /** The key's bytes, for the code that opens with them and nothing else. */
        public function exposeBytes(): string {}

        /** The public half: what is published so that others can seal values for it. */
        public function public(): BoxPublicKey {}

        /**
         * What the box `sealed` holds, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed for another key, is
         *                     shorter than a box, or was changed since
         */
        public function open(#[SensitiveParameter] string $sealed): Secret {}

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array {}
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
        public function __construct(#[SensitiveParameter] string $bytes) {}

        /**
         * The key whose point `text` writes in base64url without padding, as `p256dh` is written.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and as the
         *                  constructor refuses
         */
        public static function fromBase64url(#[SensitiveParameter] string $text): self {}

        /** The point's 65 bytes. */
        public function bytes(): string {}

        /** The point in base64url without padding. */
        public function base64url(): string {}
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
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null) {}

        /**
         * The key whose scalar is `secret`'s bytes, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 32 bytes
         */
        public static function of(Secret $secret): self {}

        /**
         * The key whose scalar `secret` writes in base64url without padding, named after it.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and of
         *                  {@see Reason::Invalid} where it is not 32 bytes
         */
        public static function fromBase64url(Secret $secret): self {}

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string {}

        /** The scalar's bytes, for the code that agrees or opens with them and nothing else. */
        public function exposeBytes(): string {}

        /**
         * The public half: what is handed out so that others can agree a secret with it.
         *
         * @throws CryptoError of {@see Failure::Refused} where the scalar is zero or not below the
         *                     curve's order
         */
        public function public(): AgreementPublicKey {}

        /**
         * The secret the key agrees with `with`: the `x` coordinate of the point they make together,
         * 32 bytes, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Refused} where `with` is not on the curve, or the
         *                     scalar is not one of the curve's
         */
        public function agree(AgreementPublicKey $with): Secret {}

        /**
         * What the push message `sealed` holds, for the browser whose private key this is and whose
         * `auth` secret is `auth`, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed for another browser,
         *                     changed since, or is not a coded body, and of {@see Failure::Refused}
         *                     where the scalar is not one of the curve's
         */
        public function openPush(AuthSecret $auth, #[SensitiveParameter] string $sealed): Secret {}

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array {}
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
        public function __construct(#[SensitiveParameter] string $secret, ?string $name = null) {}

        /**
         * The secret whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where they are not 16 bytes
         */
        public static function of(Secret $secret): self {}

        /**
         * The secret `secret` writes in base64url without padding, as a browser hands out `auth`.
         *
         * @throws KeyError of {@see Reason::Encoding} where it is not so written, and of
         *                  {@see Reason::Invalid} where it is not 16 bytes
         */
        public static function fromBase64url(Secret $secret): self {}

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string {}

        /** Its bytes, for the code that seals or opens with them and nothing else. */
        public function exposeBytes(): string {}

        /**
         * What a dump shows of it: its name and its redaction.
         *
         * @return array{name: ?string, key: string}
         */
        public function __debugInfo(): array {}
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
        public function __construct(AgreementPublicKey $public, AuthSecret $auth) {}

        /**
         * The subscription a browser's `p256dh` and `auth` write, each in base64url without padding,
         * as the Push API hands them out.
         *
         * @throws KeyError as either refuses, the key first
         */
        public static function fromBase64url(#[SensitiveParameter] string $p256dh, Secret $auth): self {}

        /** The browser's `auth` secret, which shows nothing of itself. */
        public function auth(): AuthSecret {}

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
        ): string {}

        /**
         * What a dump shows of it: the browser's key in base64url, and its `auth` secret's redaction.
         *
         * @return array{public: string, auth: string}
         */
        public function __debugInfo(): array {}
    }
}
