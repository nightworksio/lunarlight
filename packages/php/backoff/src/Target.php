<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use ValueError;

/**
 * What a failure was about, such as the site a request asked a service about, kept as the 32-bit
 * FNV-1a hash of its UTF-8.
 *
 * One site that makes a service fail says something about that site, not about the service, so a
 * {@see Breaker} counts a failure about the target it counted last once. A breaker is kept in a
 * store, often one that other processes read too, so it holds the hash and not the text: it is the
 * same size for every target, and it never holds a host, an address or anything else the caller
 * named. The hash is the same in every language:
 *
 *     hash = 2,166,136,261
 *     for each byte of the UTF-8: hash = (hash XOR byte) × 16,777,619, kept to 32 bits
 */
final readonly class Target
{
    /** The most a hash is: what 32 bits hold. */
    public const int MOST = 0xFFFF_FFFF;

    private function __construct(private int $hash) {}

    /** The target `name` stands for. */
    public static function of(string $name): self
    {
        $hash = 0x811C_9DC5;
        $length = \strlen($name);
        for ($at = 0; $at < $length; $at++) {
            // The product of a hash and the prime stays within 57 bits, so it never passes 64.
            $hash = (($hash ^ \ord($name[$at])) * 0x0100_0193) & self::MOST;
        }

        return new self($hash);
    }

    /**
     * The target whose hash is `hash`, as a breaker kept elsewhere holds it.
     *
     * @throws ValueError where `hash` is not from 0 to {@see Target::MOST}
     */
    public static function hashed(int $hash): self
    {
        if ($hash < 0 || $hash > self::MOST) {
            throw new ValueError("a target's hash is a number from 0 to 4294967295, not {$hash}");
        }

        return new self($hash);
    }

    /** Its hash. */
    public function get(): int
    {
        return $this->hash;
    }
}
