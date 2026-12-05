<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use SensitiveParameter;

/**
 * An RSA key as OpenSSL reads one, made from the two numbers it is published as.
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

    /** `SEQUENCE { OBJECT IDENTIFIER rsaEncryption, NULL }` */
    private const string ALGORITHM = "\x30\x0D\x06\x09\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01\x05\x00";

    private const string SEQUENCE = "\x30";
    private const string INTEGER = "\x02";
    private const string BIT_STRING = "\x03";

    /** Nothing where the numbers are not a key that is worth checking with. */
    public static function pem(#[SensitiveParameter] string $modulus, #[SensitiveParameter] string $exponent): ?string
    {
        $modulus = ltrim($modulus, "\0");
        $exponent = ltrim($exponent, "\0");
        $length = \strlen($modulus);
        if ($length < self::SHORTEST || $length > self::LONGEST || !self::odd($modulus)
            || \strlen($exponent) > 5 || hexdec(bin2hex($exponent)) > self::LARGEST_EXPONENT
            || $exponent === "\x01" || !self::odd($exponent)
        ) {
            return null;
        }
        $modulus = self::long(self::INTEGER, self::positive($modulus));
        $exponent = self::positive($exponent);
        $key = self::long(self::SEQUENCE, $modulus . self::INTEGER . \chr(\strlen($exponent)) . $exponent);
        $der = self::long(self::SEQUENCE, self::ALGORITHM . self::long(self::BIT_STRING, "\0{$key}"));

        return "-----BEGIN PUBLIC KEY-----\n"
            . chunk_split(base64_encode($der), 64, "\n")
            . "-----END PUBLIC KEY-----\n";
    }

    private static function odd(#[SensitiveParameter] string $number): bool
    {
        return $number !== '' && (\ord($number[-1]) & 1) === 1;
    }

    /** A number with its highest bit set reads as a negative one, unless there is a zero before it. */
    private static function positive(#[SensitiveParameter] string $number): string
    {
        return $number[0] > "\x7F" ? "\0{$number}" : $number;
    }

    /** Anything of more than 255 bytes, which all but the exponent is. */
    private static function long(string $kind, #[SensitiveParameter] string $content): string
    {
        return "{$kind}\x82" . pack('n', \strlen($content)) . $content;
    }
}
