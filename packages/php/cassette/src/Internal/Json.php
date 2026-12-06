<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use JsonException;
use Lunarlight\Bytes\Pcre;
use SensitiveParameter;
use stdClass;

/**
 * JSON, read as every reader of the format reads it.
 *
 * An object is a `stdClass` and a list an array, so the two stay apart, as they do in the file.
 *
 * @internal
 */
final class Json
{
    /**
     * The deepest a document nests, in lists and objects, that is read. PHP counts a value
     * inside the deepest list as one more, so this reads 127 levels, where the Rust reader stops
     * before the 128th.
     */
    private const int DEPTH = 128;

    /** What every writer of a cassette writes a string as: `/` and every character as itself. */
    public const int WRITTEN = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS;

    /** An escaped U+0000, and the backslashes before it that are not its own. */
    private const string ESCAPED_NUL = '/(?<!\\\\)((?:\\\\\\\\)*)\\\\u0000/';

    /** A number as JSON writes one, with the spaces it allows around it. */
    private const string NUMBER = '/\A[ \t\n\r]*-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?[ \t\n\r]*\z/';

    /**
     * The value the JSON `text` holds, in a list of one, or null where it is none: also where
     * it nests deeper than {@see Json::DEPTH}, holds a number no double holds, or escapes half of
     * a character. Every reader of the format refuses those alike.
     *
     * @return array{mixed}|null
     */
    public static function decoded(#[SensitiveParameter] string $text): ?array
    {
        try {
            $value = json_decode($text, false, self::DEPTH, JSON_THROW_ON_ERROR);
        } catch (JsonException $wrong) {
            return $wrong->getCode() === JSON_ERROR_INVALID_PROPERTY_NAME ? self::withNul($text) : null;
        }

        return self::finite($value) ? [$value] : null;
    }

    /** The text of the JSON string `raw`, or null where it is none. */
    public static function string(#[SensitiveParameter] string $raw): ?string
    {
        $core = Text::trim($raw);
        // A list or an object is no string, and is not read through to learn that.
        if (!str_starts_with($core, '"')) {
            return null;
        }
        $value = json_decode($core);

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

    /**
     * The value of a document that has a name starting with U+0000 in it, which PHP cannot give
     * an object. Each U+0000 is read as a noncharacter the text does not hold, and a string that
     * is a value has its U+0000 back. A name keeps the noncharacter: a reader passes over a name
     * it does not know, and two documents that are compared write it alike.
     *
     * @return array{mixed}|null
     */
    private static function withNul(#[SensitiveParameter] string $text): ?array
    {
        foreach (range(0xFDD0, 0xFDEF) as $code) {
            $stand = (string) Bytes::character($code);
            if (!str_contains($text, $stand) && stripos($text, \sprintf('\\u%04x', $code)) === false) {
                $written = Pcre::replaced(self::ESCAPED_NUL, \sprintf('$1\\\\u%04x', $code), $text);
                $decoded = self::decoded($written);

                return $decoded === null ? null : [self::restored($decoded[0], $stand)];
            }
        }

        return null;
    }

    /** `value` with each `stand` in a string that is a value as U+0000. */
    private static function restored(#[SensitiveParameter] mixed $value, #[SensitiveParameter] string $stand): mixed
    {
        if (\is_string($value)) {
            return str_replace($stand, "\0", $value);
        }
        if (\is_array($value)) {
            return array_map(static fn(mixed $item): mixed => self::restored($item, $stand), $value);
        }
        if ($value instanceof stdClass) {
            foreach (get_object_vars($value) as $name => $held) {
                $value->{$name} = self::restored($held, $stand);
            }
        }

        return $value;
    }

    /** Whether every number in `value` is one a double holds, which PHP reads as infinite where not. */
    private static function finite(#[SensitiveParameter] mixed $value): bool
    {
        if (\is_float($value)) {
            return is_finite($value);
        }
        if ($value instanceof stdClass) {
            $value = get_object_vars($value);
        }

        return !\is_array($value) || array_all($value, self::finite(...));
    }
}
