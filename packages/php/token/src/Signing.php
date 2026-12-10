<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use Lunarlight\Clock\Clock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;
use Lunarlight\Token\Internal\Drawn;
use Lunarlight\Token\Internal\Parts;
use Lunarlight\Token\Internal\Seconds;
use Random\Randomizer;
use SensitiveParameter;

/**
 * The one key new tokens are signed with, by its id.
 *
 * HMAC-SHA-256 under a shared key is the default: the application that mints a token is the one
 * that reads it. Ed25519 is for one that mints tokens another reads, which holds only the public
 * half. The key, not the token, says which: a token names no algorithm, so none can be asked for.
 * A key is rotated by signing with a new one while {@see Keys} still reads under the old.
 */
final readonly class Signing
{
    private function __construct(
        #[SensitiveParameter]
        private string $id,
        private SharedKey|PrivateKey $key,
    ) {}

    /**
     * The shared key `key`, by `id`, that signs with HMAC-SHA-256.
     *
     * @throws TokenError as `bad_key_id` where `id` is no key id, and `weak_key` where `key` is
     *                    shorter than {@see Keys::FEWEST_KEY_BYTES}
     */
    public static function hmac(#[SensitiveParameter] string $id, SharedKey $key): self
    {
        return new self(Keys::id($id), Keys::strong($key));
    }

    /**
     * The private key `key`, by `id`, that signs with Ed25519.
     *
     * @throws TokenError as `bad_key_id` where `id` is no key id, and `wrong_key` where `key` is not
     *                    an Ed25519 key
     */
    public static function ed25519(#[SensitiveParameter] string $id, PrivateKey $key): self
    {
        $id = Keys::id($id);

        return $key->kind() === KeyKind::Ed25519 ? new self($id, $key) : throw new TokenError(Kind::WrongKey);
    }

    /** The id written into every token it signs. */
    public function id(): string
    {
        return $this->id;
    }

    /**
     * A token as `mint` asks, signed with this key, issued at the second `clock` reads, with its
     * nonce drawn from `random`, the host's own where none is given.
     *
     * @throws TokenError in the order they are asked: as `bad_purpose`, `bad_lasts` and
     *                    `bad_subject` where `mint` is outside what a token carries, `bad_time` where
     *                    the clock reads before 1970 or so late that the token would expire past
     *                    {@see Format::MOST_SECOND}, `unrandom` where `random` had no bytes to give,
     *                    and `crypto` where this host cannot sign with the key
     */
    public function mint(Clock $clock, Mint $mint, ?Randomizer $random = null): Minted
    {
        if (!Parts::name($mint->purpose)) {
            throw new TokenError(Kind::BadPurpose);
        }
        if ($mint->lasts < 1 || $mint->lasts > Format::MOST_LIFE) {
            throw new TokenError(Kind::BadLasts);
        }
        $subject = $mint->subject;
        $long = $subject !== null && \strlen($subject) > Format::MOST_SUBJECT_BYTES;
        if ($subject === '' || $long || ($subject !== null && !mb_check_encoding($subject, 'UTF-8'))) {
            throw new TokenError(Kind::BadSubject);
        }
        $issued = Seconds::of($clock->now());
        // Asked before the sum, which then stays within an integer.
        if ($issued < 0 || $issued > Format::MOST_SECOND - $mint->lasts) {
            throw new TokenError(Kind::BadTime);
        }
        $expires = $issued + $mint->lasts;
        $nonce = Drawn::bytes($random, Format::NONCE_BYTES);
        $unsigned = Parts::unsigned($this->id, $mint->purpose, $issued, $expires, $nonce, $subject);
        $token = new Token(Secret::of($unsigned . '.' . Base64Url::encoded($this->sign(Parts::signed($unsigned)))));

        return new Minted($token, $token->hash(), Seconds::at($issued), Seconds::at($expires));
    }

    /**
     * The signature of `message` by this key.
     *
     * @throws TokenError as `crypto` where this host cannot sign with the key
     */
    private function sign(#[SensitiveParameter] string $message): string
    {
        if ($this->key instanceof SharedKey) {
            return hash_hmac('sha256', $message, $this->key->secret()->expose(), true);
        }

        // Signing::ed25519 takes an Ed25519 key alone, and each holds its seed.
        // @infection-ignore-all equivalent: an Ed25519 key always holds its seed
        return Ed25519::signed($this->key, $message)
            ?? throw new TokenError(Kind::Crypto, 'the key has no Ed25519 seed to sign with');
    }

    /** @return array{id: string, algorithm: string} */
    public function __debugInfo(): array
    {
        $algorithm = $this->key instanceof SharedKey ? Algorithm::HmacSha256 : Algorithm::Ed25519;

        return ['id' => $this->id, 'algorithm' => $algorithm->name];
    }
}
