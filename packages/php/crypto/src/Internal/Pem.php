<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Internal;

use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * The PEM armour keys travel in (RFC 7468): DER in base64, between a `BEGIN` and an `END` line
 * that name what it is.
 *
 * @internal
 */
final class Pem
{
    public const string PRIVATE_KEY = 'PRIVATE KEY';
    public const string RSA_PRIVATE_KEY = 'RSA PRIVATE KEY';
    public const string EC_PRIVATE_KEY = 'EC PRIVATE KEY';
    public const string PUBLIC_KEY = 'PUBLIC KEY';
    public const string RSA_PUBLIC_KEY = 'RSA PUBLIC KEY';

    private const string BEGIN = '-----BEGIN ';
    private const string END = '-----END ';
    private const string DASHES = '-----';

    /** The PEM block of `der` labelled `label`, in lines of 64 characters. */
    public static function armour(#[SensitiveParameter] string $der, #[SensitiveParameter] string $label): string
    {
        return self::BEGIN . $label . self::DASHES . "\n"
            . chunk_split(base64_encode($der), 64, "\n")
            . self::END . $label . self::DASHES . "\n";
    }

    /**
     * The label and the DER of the one PEM block that is the whole of `text`, with only white
     * space around it.
     *
     * Text before or after the block is refused, and so is a second block: either would let a
     * file hold another key than the one that is read. A block with headers, which is how an
     * encrypted key is written, is refused for its colon.
     *
     * @return ?array{string, string}
     */
    public static function unarmour(#[SensitiveParameter] string $text): ?array
    {
        if (!Utf8::is($text)) {
            return null;
        }
        $trimmed = Text::trimmed($text);
        if (!str_starts_with($trimmed, self::BEGIN)) {
            return null;
        }
        $opened = substr($trimmed, \strlen(self::BEGIN));
        $at = strpos($opened, self::DASHES);
        if ($at === false) {
            return null;
        }
        $label = substr($opened, 0, $at);
        $after = substr($opened, $at + \strlen(self::DASHES));
        if (!str_ends_with($after, self::DASHES)) {
            return null;
        }
        $rest = substr($after, 0, -\strlen(self::DASHES));
        $end = strrpos($rest, self::END);
        if ($end === false || substr($rest, $end + \strlen(self::END)) !== $label) {
            return null;
        }
        $inner = substr($rest, 0, $end);
        if (str_contains($inner, self::DASHES)) {
            return null;
        }
        $der = self::decoded($inner);

        return $der === null ? null : [$label, $der];
    }

    /** The bytes `inner` holds in base64, read across any white space of ASCII and ending at its padding. */
    private static function decoded(#[SensitiveParameter] string $inner): ?string
    {
        $written = str_replace([' ', "\t", "\n", "\f", "\r"], '', $inner);
        if (\strlen($written) % 4 !== 0) {
            return null;
        }
        $der = '';
        $padded = false;
        foreach ($written === '' ? [] : str_split($written, 4) as $quad) {
            $bytes = base64_decode($quad, true);
            if ($padded || !\is_string($bytes) || base64_encode($bytes) !== $quad) {
                return null;
            }
            $der .= $bytes;
            $padded = \strlen($bytes) < 3;
        }

        return $der;
    }
}
