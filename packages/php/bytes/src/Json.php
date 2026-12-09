<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;
use stdClass;

/**
 * JSON that somebody else wrote, an issuer, a token's sender or a vendor, read as the Rust crates
 * read it with serde_json, so that a key set, a header, a token's claims and a delivery get the same
 * answer in every language.
 *
 * `json_decode` takes a number past the largest there is as infinite, where serde_json refuses it,
 * and into an object it takes no member whose name starts with NUL, where serde_json takes any
 * name. So an object is read into an array, and a value that holds an infinite number is refused.
 * Both count lists and objects alike: within 127 of them, and no deeper.
 *
 * @internal
 */
final class Json
{
    /** One more than the most lists and objects one may be within, as `json_decode` counts them. */
    private const int DEPTH = 128;

    /** What JSON writes between its values and around them. */
    private const string SPACE = " \t\n\r";

    /**
     * The members of the object `json` holds, or null where it holds another value or is not JSON as
     * the Rust crate reads it.
     *
     * @return ?array<mixed>
     */
    public static function object(#[SensitiveParameter] string $json): ?array
    {
        // Read into arrays, an object and a list are told apart by what the text opens with: of
        // JSON that is read, only an object opens with a brace.
        if (!str_starts_with(ltrim($json, self::SPACE), '{')) {
            return null;
        }
        $value = json_decode($json, true, self::DEPTH);

        return \is_array($value) && !self::endless($value) ? $value : null;
    }

    /**
     * Whether `json` is JSON as the Rust crate reads it, holding any value: a reader that takes any
     * value and asks an object's members answers alike for every value that is no object.
     */
    public static function valid(#[SensitiveParameter] string $json): bool
    {
        $value = json_decode($json, true, self::DEPTH);

        return json_last_error() === JSON_ERROR_NONE && !self::endless([$value]);
    }

    /**
     * Whether the member `name` of the object `json` holds is a list, where {@see Json::object()}
     * reads the object: an array read from JSON is no list where it was an empty object, or one
     * whose names are 0, 1 and so on.
     *
     * The text is read again into objects, with each `\u0000` read as `\u0001`, as `json_decode`
     * takes no member whose name starts with NUL into an object. An escape is only ever within a
     * string, and swapping one character of a string for another changes no value's shape.
     */
    public static function listed(#[SensitiveParameter] string $json, string $name): bool
    {
        $shape = json_decode(str_replace('\u0000', '\u0001', $json), false, self::DEPTH);

        return $shape instanceof stdClass && \is_array($shape->{$name} ?? null);
    }

    /**
     * Whether `value` holds a number past the largest there is, which `json_decode` reads as
     * infinite. The values are walked with a list of their own, so that no depth reaches the stack.
     *
     * @param array<mixed> $value
     */
    private static function endless(#[SensitiveParameter] array $value): bool
    {
        $left = [$value];
        while ($left !== []) {
            $next = array_pop($left);
            if (\is_array($next)) {
                foreach ($next as $inner) {
                    $left[] = $inner;
                }
            } elseif (\is_float($next) && is_infinite($next)) {
                return true;
            }
        }

        return false;
    }
}
