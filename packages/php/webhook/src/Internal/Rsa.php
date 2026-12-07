<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Crypto\PublicKey;
use SensitiveParameter;

/**
 * Which RSA keys a token is checked with: those the Rust implementation checks with.
 *
 * @internal
 */
final class Rsa
{
    /** The lengths, in bytes, a modulus may have: 2048 to 8192 bits. */
    private const int SHORTEST = 256;
    private const int LONGEST = 1024;

    /** The largest exponent. Every bit more is work for whoever checks a signature. */
    private const int LARGEST_EXPONENT = (1 << 33) - 1;

    /**
     * Whether `key` is an RSA key worth checking with: a modulus of 2048 to 8192 bits, counted
     * without leading zero bytes, and an odd exponent above 1 and at most 2^33 - 1.
     */
    public static function takes(PublicKey $key): bool
    {
        $material = $key->material();
        if ($material['kind'] !== 'rsa') {
            return false;
        }
        ['modulus' => $modulus, 'exponent' => $exponent] = $material;
        $length = \strlen($modulus);

        return $length >= self::SHORTEST && $length <= self::LONGEST && self::odd($modulus)
            && \strlen($exponent) <= 5 && hexdec(bin2hex($exponent)) <= self::LARGEST_EXPONENT
            && $exponent !== "\x01" && self::odd($exponent);
    }

    private static function odd(#[SensitiveParameter] string $number): bool
    {
        return (\ord($number[-1]) & 1) === 1;
    }
}
