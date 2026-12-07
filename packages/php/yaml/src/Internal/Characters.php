<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * What a character of YAML is, as the scanner asks. A character is one of UTF-8, and NUL stands
 * for the end of the text.
 *
 * @internal
 */
final class Characters
{
    public const string BOM = "\u{FEFF}";

    /** The characters of a URI besides letters, digits and `-`. */
    private const string URI = "#;/?:@&=+$,_.!~*'()[]%";

    public static function isZ(#[SensitiveParameter] string $c): bool
    {
        return $c === "\0";
    }

    public static function isBreak(#[SensitiveParameter] string $c): bool
    {
        return $c === "\n" || $c === "\r";
    }

    public static function isBreakz(#[SensitiveParameter] string $c): bool
    {
        return self::isBreak($c) || self::isZ($c);
    }

    public static function isBlank(#[SensitiveParameter] string $c): bool
    {
        return $c === ' ' || $c === "\t";
    }

    public static function isBlankOrBreakz(#[SensitiveParameter] string $c): bool
    {
        return self::isBlank($c) || self::isBreakz($c);
    }

    public static function isDigit(#[SensitiveParameter] string $c): bool
    {
        return \strlen($c) === 1 && ctype_digit($c);
    }

    public static function isAlpha(#[SensitiveParameter] string $c): bool
    {
        return \strlen($c) === 1 && (ctype_alnum($c) || $c === '_' || $c === '-');
    }

    public static function isHex(#[SensitiveParameter] string $c): bool
    {
        return \strlen($c) === 1 && ctype_xdigit($c);
    }

    public static function isFlow(#[SensitiveParameter] string $c): bool
    {
        return $c === ',' || $c === '[' || $c === ']' || $c === '{' || $c === '}';
    }

    public static function isYamlNonBreak(#[SensitiveParameter] string $c): bool
    {
        return !self::isBreakz($c) && $c !== self::BOM;
    }

    public static function isYamlNonSpace(#[SensitiveParameter] string $c): bool
    {
        return self::isYamlNonBreak($c) && !self::isBlank($c);
    }

    public static function isAnchorChar(#[SensitiveParameter] string $c): bool
    {
        return self::isYamlNonSpace($c) && !self::isFlow($c);
    }

    public static function isUriChar(#[SensitiveParameter] string $c): bool
    {
        return (self::isAlpha($c) && $c !== '_') || (\strlen($c) === 1 && str_contains(self::URI, $c));
    }

    public static function isTagChar(#[SensitiveParameter] string $c): bool
    {
        return self::isUriChar($c) && !self::isFlow($c) && $c !== '!';
    }

    /** The character of code `code`, which is refused at `mark` where no character has it. */
    public static function of(int $code, Marker $mark, string $message): string
    {
        if ($code > 0x10FFFF || ($code >= 0xD800 && $code <= 0xDFFF)) {
            throw new ScanError($mark, $message);
        }

        return (string) mb_chr($code, 'UTF-8');
    }
}
