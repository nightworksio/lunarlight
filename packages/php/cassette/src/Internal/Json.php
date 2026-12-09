<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Json as BytesJson;
use SensitiveParameter;

/**
 * JSON, read as every reader of the format reads it.
 *
 * An object is a `stdClass` and a list an array, so the two stay apart, as they do in the file.
 *
 * @internal
 */
final class Json
{
    /** What every writer of a cassette writes a string as: `/` and every character as itself. */
    public const int WRITTEN = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS;

    /** A number as JSON writes one, with the spaces it allows around it. */
    private const string NUMBER = '/\A[ \t\n\r]*-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?[ \t\n\r]*\z/';

    /**
     * The value the JSON `text` holds, in a list of one, or null where it is none: also where
     * it nests deeper than 127 lists and objects, holds a number no double holds, or escapes half
     * of a character. Every reader of the format refuses those alike, and reads a name that starts
     * with U+0000 as any other, as {@see BytesJson::tree()} does.
     *
     * @return array{mixed}|null
     */
    public static function decoded(#[SensitiveParameter] string $text): ?array
    {
        return BytesJson::tree($text);
    }

    /** The text of the JSON string `raw`, or null where it is none. */
    public static function string(#[SensitiveParameter] string $raw): ?string
    {
        $core = Text::trim($raw);
        // A list or an object is no string, and is not read through to learn that.
        $value = str_starts_with($core, '"') ? json_decode($core) : null;

        return \is_string($value) ? $value : null;
    }

    /** `text` as a JSON string, as every writer of the format writes one. */
    public static function quoted(#[SensitiveParameter] string $text): string
    {
        return json_encode($text, self::WRITTEN | JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR);
    }

    /** Whether `text` is a JSON number that a double holds. */
    public static function isNumber(#[SensitiveParameter] string $text): bool
    {
        return preg_match(self::NUMBER, $text) === 1 && is_finite((float) Text::trim($text));
    }
}
