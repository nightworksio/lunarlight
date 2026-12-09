<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use SensitiveParameter;
use Stringable;

/**
 * A token kept as the SHA-256 of itself, written `sha256:` and 64 lowercase hex digits.
 *
 * Whoever issues a token keeps this and never the token, so a copy of the store opens nothing: a
 * token has 128 bits or more of random in it, so its hash cannot be guessed back. Two are compared
 * in constant time, so a lookup by a presented token does not tell how much of a kept hash it
 * matched.
 */
final readonly class Hash implements Stringable
{
    /** What a kept hash starts with: the name of the hash, so another can follow it. */
    public const string PREFIX = 'sha256:';

    /** A kept hash, as it is written. */
    private const string WRITTEN = '/^sha256:[0-9a-f]{64}$/D';

    private function __construct(#[SensitiveParameter] private string $hex) {}

    /** The hash of `token`, as it is presented. */
    public static function of(#[SensitiveParameter] string $token): self
    {
        return new self(hash('sha256', $token));
    }

    /**
     * The hash a store kept, as {@see Hash::__toString()} writes it.
     *
     * @throws TokenError as `bad_hash` where it is not `sha256:` and 64 lowercase hex digits
     */
    public static function read(#[SensitiveParameter] string $written): self
    {
        if (preg_match(self::WRITTEN, $written) !== 1) {
            throw new TokenError(Kind::BadHash);
        }

        return new self(substr($written, \strlen(self::PREFIX)));
    }

    /** The 64 lowercase hex digits, without the prefix. */
    public function hex(): string
    {
        return $this->hex;
    }

    /** Whether this is the hash of `token`, compared in constant time. */
    public function holds(#[SensitiveParameter] string $token): bool
    {
        return $this->equals(self::of($token));
    }

    /** Whether the two are the same hash, compared in constant time. */
    public function equals(self $other): bool
    {
        return hash_equals($this->hex, $other->hex);
    }

    /**
     * The first of `hashes` that `token` is the hash of, where one is, each compared in constant
     * time: what a caller that keeps a few hashes of one owner looks a presented token up by.
     *
     * @param iterable<self> $hashes
     */
    public static function among(#[SensitiveParameter] iterable $hashes, #[SensitiveParameter] string $token): ?self
    {
        $presented = self::of($token);
        foreach ($hashes as $hash) {
            if ($hash->equals($presented)) {
                return $hash;
            }
        }

        return null;
    }

    public function __toString(): string
    {
        return self::PREFIX . $this->hex;
    }
}
