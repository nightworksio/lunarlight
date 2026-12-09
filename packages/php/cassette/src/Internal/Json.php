<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use JsonException;
use Lunarlight\Bytes\Lists;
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
            $stand = Bytes::character($code);
            if (!str_contains($text, $stand) && stripos($text, \sprintf('\\u%04x', $code)) === false) {
                $written = self::nulsAs($text, \sprintf('\\u%04x', $code));
                $decoded = self::decoded($written);

                return $decoded === null ? null : [self::restored($decoded[0], $stand)];
            }
        }

        return null;
    }

    /**
     * `text` with each escaped U+0000 written as `escape`. An escape is a run of backslashes of an
     * odd length before `u0000`: each pair of a run is an escaped backslash, and the run is read
     * whole, where a pattern that repeats the pair takes a frame of PCRE's stack for each and gives
     * up on a run of some thousands.
     */
    private static function nulsAs(#[SensitiveParameter] string $text, #[SensitiveParameter] string $escape): string
    {
        $written = '';
        $copied = 0;
        $at = 0;
        while (($run = strpos($text, '\\', $at)) !== false) {
            $length = strspn($text, '\\', $run);
            $at = $run + $length;
            if ($length % 2 === 1 && substr($text, $at, 5) === 'u0000') {
                $written .= substr($text, $copied, $at - 1 - $copied) . $escape;
                $at += 5;
                $copied = $at;
            }
        }

        return $written . substr($text, $copied);
    }

    /** `value` with each `stand` in a string that is a value as U+0000. */
    private static function restored(#[SensitiveParameter] mixed $value, #[SensitiveParameter] string $stand): mixed
    {
        if (\is_string($value)) {
            return str_replace($stand, "\0", $value);
        }
        if (\is_array($value)) {
            return Lists::map(static fn(
                #[SensitiveParameter]
                mixed $item,
            ): mixed => self::restored($item, $stand), $value);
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

        return !\is_array($value) || Lists::all($value, self::finite(...));
    }
}
