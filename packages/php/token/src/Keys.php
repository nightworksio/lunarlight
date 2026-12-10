<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use Countable;
use Lunarlight\Clock\Clock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Token\Internal\Parts;
use Lunarlight\Token\Internal\Seconds;
use SensitiveParameter;

/**
 * Every key a token is read under, by its id.
 *
 * The key that signs new tokens is one of them, and the keys it replaced stay until the last token
 * they signed has expired, so a key is rotated without a token in flight being refused. Each id
 * names one key, and the key says how the token is checked.
 */
final readonly class Keys implements Countable
{
    /** The fewest bytes of a shared key: 256 bits, as many as the HMAC's hash has. */
    public const int FEWEST_KEY_BYTES = 32;

    /** @param list<array{string, SharedKey|PublicKey}> $keys */
    private function __construct(#[SensitiveParameter] private array $keys) {}

    /** No keys yet: every token is refused as `unknown_key` until one is added. */
    public static function none(): self
    {
        return new self([]);
    }

    /**
     * These keys and the shared key `key`, by `id`, that reads HMAC-SHA-256.
     *
     * @throws TokenError as `bad_key_id` where `id` is no key id or names a key already here, and
     *                    `weak_key` where `key` is shorter than {@see Keys::FEWEST_KEY_BYTES}
     */
    public function hmac(#[SensitiveParameter] string $id, SharedKey $key): self
    {
        return $this->with($this->fresh($id), self::strong($key));
    }

    /**
     * These keys and the public key `key`, by `id`, that reads Ed25519.
     *
     * @throws TokenError as `bad_key_id` where `id` is no key id or names a key already here, and
     *                    `wrong_key` where `key` is not an Ed25519 key
     */
    public function ed25519(#[SensitiveParameter] string $id, PublicKey $key): self
    {
        $id = $this->fresh($id);

        return $key->kind() === KeyKind::Ed25519 ? $this->with($id, $key) : throw new TokenError(Kind::WrongKey);
    }

    /**
     * The ids of the keys, in the order they were added.
     *
     * @return list<string>
     */
    public function ids(): array
    {
        return array_column($this->keys, 0);
    }

    public function count(): int
    {
        return \count($this->keys);
    }

    /**
     * The claims of `presented`, where it is a token for what `expect` says, signed under one of
     * these keys, at the time `clock` reads.
     *
     * It is read in this order, and refused at the first step it fails: the purpose expected, the
     * form, the version, the key id, the signature, the purpose and the times. Nothing a token
     * claims is believed before its signature holds. A token used once is spent with its
     * {@see Claims::$spend} and {@see Claims::once()} after this.
     *
     * @throws TokenError as `bad_purpose` where the purpose expected is no purpose a token carries;
     *                    then, of the token, as `malformed`, `unknown_version`, `unknown_key`,
     *                    `bad_signature`, `wrong_purpose`, `not_yet_valid` and `expired`
     */
    public function read(Clock $clock, #[SensitiveParameter] string $presented, Expect $expect): Claims
    {
        if (!Parts::name($expect->purpose)) {
            throw new TokenError(Kind::BadPurpose);
        }
        $parts = Parts::read($presented);
        $key = $this->key($parts->keyId) ?? throw new TokenError(Kind::UnknownKey);
        if (!self::holds($key, Parts::signed($parts->signed), $parts->signature)) {
            throw new TokenError(Kind::BadSignature);
        }
        if ($parts->purpose !== $expect->purpose) {
            throw new TokenError(Kind::WrongPurpose);
        }
        $now = Seconds::of($clock->now());
        $leeway = min(max($expect->leeway, 0), Format::MOST_LIFE);
        if ($now + $leeway < $parts->issued) {
            throw new TokenError(Kind::NotYetValid);
        }
        // Both are far within an integer: eleven digits, and 400 days.
        $until = $parts->expires + $leeway;
        if ($now >= $until) {
            throw new TokenError(Kind::Expired);
        }

        return new Claims(
            $parts->keyId,
            $parts->purpose,
            Seconds::at($parts->issued),
            Seconds::at($parts->expires),
            $parts->subject,
            new Spend(Hash::of($presented), Seconds::at($until)),
        );
    }

    /**
     * `id`, where it is a key id.
     *
     * @internal
     *
     * @throws TokenError as `bad_key_id` where it is not
     */
    public static function id(#[SensitiveParameter] string $id): string
    {
        return Parts::name($id) ? $id : throw new TokenError(Kind::BadKeyId);
    }

    /**
     * `key`, where it is long enough to sign a token with.
     *
     * @internal
     *
     * @throws TokenError as `weak_key` where it is shorter than {@see Keys::FEWEST_KEY_BYTES}
     */
    public static function strong(SharedKey $key): SharedKey
    {
        return \strlen($key->secret()->expose()) >= self::FEWEST_KEY_BYTES ? $key : throw new TokenError(Kind::WeakKey);
    }

    /** @return array<string, string> each id and the algorithm its key reads, never a key */
    public function __debugInfo(): array
    {
        $shown = [];
        foreach ($this->keys as [$id, $key]) {
            $shown[$id] = ($key instanceof SharedKey ? Algorithm::HmacSha256 : Algorithm::Ed25519)->name;
        }

        return $shown;
    }

    /**
     * Whether `signature` is `key`'s of `message`. A signature of another length than the key's
     * is checked by no key of its kind, and refused without asking.
     */
    private static function holds(
        SharedKey|PublicKey $key,
        #[SensitiveParameter]
        string $message,
        #[SensitiveParameter]
        string $signature,
    ): bool {
        if ($key instanceof SharedKey) {
            return \strlen($signature) === Format::HMAC_BYTES
                && hash_equals(hash_hmac('sha256', $message, $key->secret()->expose(), true), $signature);
        }

        // It refuses a signature of another length than Format::ED25519_BYTES.
        return Ed25519::verifies($key, $message, $signature);
    }

    /** The key of `id`, where one is. */
    private function key(#[SensitiveParameter] string $id): SharedKey|PublicKey|null
    {
        foreach ($this->keys as [$held, $key]) {
            if ($held === $id) {
                return $key;
            }
        }

        return null;
    }

    /**
     * `id`, where it is a key id no key here has.
     *
     * @throws TokenError as `bad_key_id` where it is not
     */
    private function fresh(#[SensitiveParameter] string $id): string
    {
        return $this->key(self::id($id)) === null ? $id : throw new TokenError(Kind::BadKeyId);
    }

    private function with(#[SensitiveParameter] string $id, SharedKey|PublicKey $key): self
    {
        return new self([...$this->keys, [$id, $key]]);
    }
}
