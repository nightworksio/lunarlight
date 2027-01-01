<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: its hashes and HMACs, its encodings and its shared
// key. The stubs of `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain
// value is a `readonly` property, which the extension serves by a getter. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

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
        public function length(): int
        {
        }

        /** The digest of `bytes` by it, as many bytes as its {@see Hash::length()}. */
        public function digest(#[SensitiveParameter] string $bytes): string
        {
        }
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
        public function __construct(Framing $framing, string $tag)
        {
        }

        /**
         * A digest of the parts alone, under no tag: only for a program that keeps digests it took
         * before it named a tag.
         */
        public static function untagged(Framing $framing): self
        {
        }

        /** Adds `part`, its bytes as they are, after those before it, and answers the same parts. */
        public function part(#[SensitiveParameter] string $part): self
        {
        }

        /** The SHA-256 of the tag and the parts added so far. More parts may be added after it. */
        public function digest(): Digest
        {
        }
    }

    /**
     * A SHA-256, of a tag and its parts as {@see Parts} framed them or of bytes as they are, written
     * as hex whole or half, and read as a bucket with no modulo bias. Only the extension makes one.
     */
    final class Digest implements Stringable
    {
        /** How many bytes a digest is. */
        public const int LENGTH = 32;

        private function __construct()
        {
        }

        /** The SHA-256 of `bytes` as they are, with no tag and no framing. */
        public static function of(#[SensitiveParameter] string $bytes): self
        {
        }

        /**
         * The digest whose 32 bytes are `bytes`, such as one kept as bytes.
         *
         * @throws ValueError where they are not 32 bytes
         */
        public static function fromBytes(string $bytes): self
        {
        }

        /** The digest's 32 bytes. */
        public function bytes(): string
        {
        }

        /** The digest as 64 lower-case hexadecimal digits. */
        public function hex(): string
        {
        }

        /** Its first 16 bytes as 32 lower-case hexadecimal digits, the first half of {@see hex()}. */
        public function halfHex(): string
        {
        }

        /**
         * The digest read as a number from 0 to `count` - 1 with no bias: its eight 32-bit words,
         * most significant byte first, and the first below the largest multiple of `count` within
         * 2^32, by its remainder; where none is, the words of the SHA-256 of its bytes, and so on.
         *
         * @throws ValueError where `count` is not from 1 to 4,294,967,295
         */
        public function bucket(int $count): int
        {
        }

        /** The digest as 64 lower-case hexadecimal digits, as {@see hex()}. */
        public function __toString(): string
        {
        }
    }

    /**
     * A subject's stable bucket in an experiment, and whether a percentage rollout reaches it: the
     * same for the same names every time, in every language.
     */
    final class Bucket
    {
        private function __construct()
        {
        }

        /**
         * The bucket of `subject` in `experiment`, from 0 to `count` - 1, each as likely as every
         * other.
         *
         * @throws ValueError where `count` is not from 1 to 4,294,967,295
         */
        public static function of(string $experiment, #[SensitiveParameter] string $subject, int $count): int
        {
        }

        /**
         * Whether `subject` is among the `percent` of subjects the rollout `name` reaches: none at 0,
         * every one at 100 and above.
         *
         * @throws ValueError where `percent` is below 0
         */
        public static function rollout(string $name, #[SensitiveParameter] string $subject, int $percent): bool
        {
        }
    }

    /**
     * Bytes written and read as a JWS, Web Authentication and a key's PEM write them. Each reader
     * takes a text in the one spelling an encoder writes and refuses every other, so no value is
     * taken under two.
     */
    final class Encoding
    {
        private function __construct()
        {
        }

        /** `bytes` in standard base64, padded. */
        public static function base64(#[SensitiveParameter] string $bytes): string
        {
        }

        /**
         * The bytes `text` writes in standard base64, padded, with no other character and no bit set
         * past the last byte, or null where it is not written so.
         */
        public static function fromBase64(#[SensitiveParameter] string $text): ?string
        {
        }

        /** `bytes` in base64url without padding, as a JWS writes them. */
        public static function base64url(#[SensitiveParameter] string $bytes): string
        {
        }

        /** The bytes `text` writes in base64url without padding, or null where it is not written so. */
        public static function fromBase64url(#[SensitiveParameter] string $text): ?string
        {
        }

        /** `bytes` in lower-case hexadecimal. */
        public static function hex(#[SensitiveParameter] string $bytes): string
        {
        }

        /**
         * The bytes `text` writes as an even number of hexadecimal digits in either case and nothing
         * else, or null where it is not.
         */
        public static function fromHex(#[SensitiveParameter] string $text): ?string
        {
        }

        /** Whether every character of `text` is a hexadecimal digit in lower case, an empty text among them. */
        public static function isLowerHex(#[SensitiveParameter] string $text): bool
        {
        }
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
    final class KeyError extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why the key could not be read. */
        public readonly Reason $reason;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        private function __construct()
        {
        }

        /** Why the key could not be read. */
        public function reason(): Reason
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

    /**
     * A key of the caller's own, 32 bytes drawn at random, that seals values with associated data,
     * in a form whose first byte is its version. One key may seal as many values as there are, as
     * each is sealed under a key of its own, derived with a salt drawn for it. A dump shows its
     * redaction, it has no string, it cannot be serialised, and its bytes leave only through
     * {@see SealingKey::exposeBytes()}.
     */
    final class SealingKey
    {
        /** The bytes of a key. */
        public const int LENGTH = 32;

        /** The version of the form, the first byte of what is sealed. */
        public const int VERSION = 1;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        /**
         * The key whose bytes are `key`, named `name` where its configuration gives it one.
         *
         * @throws KeyError of {@see Reason::Invalid} where `key` is not 32 bytes
         */
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null)
        {
        }

        /**
         * The key whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where the secret is not 32 bytes
         */
        public static function of(#[SensitiveParameter] Secret $secret): self
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** The key's bytes, for the code that seals with them and nothing else. */
        public function exposeBytes(): string
        {
        }

        /**
         * `plain` sealed under the key and bound to `bound`, data that is not in what is sealed and
         * without which it does not open. The salt and the nonce are drawn for it from `random`,
         * PHP's own where it is left out.
         *
         * @throws CryptoError of {@see Failure::Unsealable} where the randomizer gives no bytes, with
         *                     what it threw before it
         * @throws TypeError for a randomizer of another type
         */
        public function seal(
            string $bound,
            #[SensitiveParameter]
            string $plain,
            ?Randomizer $random = null,
        ): string {
        }

        /**
         * What `sealed` holds, sealed under the key and bound to `bound`, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it is of another version, was sealed
         *                     under another key or bound to other data, or was changed since
         */
        public function open(string $bound, #[SensitiveParameter] string $sealed): Secret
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
        public function __construct(#[SensitiveParameter] string $key, ?string $name = null)
        {
        }

        /**
         * The key whose bytes are `secret`'s, named after it.
         *
         * @throws KeyError of {@see Reason::Invalid} where the secret is empty
         */
        public static function of(#[SensitiveParameter] Secret $secret): self
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** The key's bytes, for the code that signs with them and nothing else. */
        public function exposeBytes(): string
        {
        }

        /** The HMAC of `message` under the key, over `hash`: as many bytes as the hash's digest. */
        public function hmac(Hash $hash, #[SensitiveParameter] string $message): string
        {
        }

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
        ): bool {
        }

        /**
         * `plain` sealed under the key as `sealing` says: a salt and a nonce drawn for it from
         * `random`, PHP's own where it is left out, then the ciphertext and the tag, under the key
         * HKDF-SHA256 derives with that salt for the sealing's purpose and cipher, bound to its
         * data. It opens with {@see SharedKey::open()} in every language.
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
        ): string {
        }

        /**
         * What `sealed` holds, sealed under the key as `sealing` says, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was sealed under another key, for
         *                     another purpose, bound to other data, with another cipher, or
         *                     changed since
         */
        public function open(Sealing $sealing, #[SensitiveParameter] string $sealed): Secret
        {
        }

        /**
         * What `sealed` holds, sealed under the key as `sealing` says in the earlier form, which
         * has no salt and which {@see SharedKey::seal()} does not write, as a secret with no name.
         * {@see SharedKey::open()} opens none of it: it is asked for by name where a store holds
         * such values, each sealed anew when next it is written. A build that reads the earlier
         * form alone opens nothing {@see SharedKey::seal()} wrote.
         *
         * @throws CryptoError of {@see Failure::Unsealed} as {@see SharedKey::open()} throws it, and
         *                     for a value {@see SharedKey::seal()} wrote
         */
        public function openEarlier(Sealing $sealing, #[SensitiveParameter] string $sealed): Secret
        {
        }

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
        ): string {
        }

        /**
         * What the coded body `sealed` holds under the key, as a secret with no name.
         *
         * @throws CryptoError of {@see Failure::Unsealed} where it was coded under other keying
         *                     material, changed since, cut short, or is not a coded body
         */
        public function openCoded(#[SensitiveParameter] string $sealed): Secret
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
}
