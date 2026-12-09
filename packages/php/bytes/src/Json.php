<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use JsonException;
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

    /** The first and the last of the noncharacters that may stand for U+0000 in a name. */
    private const int FIRST_STAND = 0xFDD0;

    private const int LAST_STAND = 0xFDEF;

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
     * The value `json` holds, in a list of one, with each object a `stdClass` and each list an
     * array, so the two stay apart as they do in the text; or null where it is not JSON as the Rust
     * crates read it, as {@see Json::object()} reads it.
     *
     * A name that starts with U+0000, which `json_decode` takes into no object, is read with a
     * noncharacter the text does not hold standing for each U+0000, and each is put back once the
     * text is read: into a value's string, and into an object's name, which PHP holds where it is
     * not made by `json_decode`.
     *
     * @return ?array{mixed}
     */
    public static function tree(#[SensitiveParameter] string $json): ?array
    {
        try {
            $value = json_decode($json, false, self::DEPTH, JSON_THROW_ON_ERROR);
        } catch (JsonException $wrong) {
            return $wrong->getCode() === JSON_ERROR_INVALID_PROPERTY_NAME ? self::withNul($json) : null;
        }

        return self::endless([$value]) ? null : [$value];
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
     * The text is read again by {@see Json::tree()}, where an object and a list stay apart.
     */
    public static function listed(#[SensitiveParameter] string $json, string $name): bool
    {
        $shape = self::tree($json)[0] ?? null;

        return $shape instanceof stdClass && \is_array($shape->{$name} ?? null);
    }

    /**
     * The value of `json`, which has a name starting with U+0000 in it, each U+0000 read as a
     * noncharacter that the text holds neither as itself nor escaped, and put back.
     *
     * @return ?array{mixed}
     */
    private static function withNul(#[SensitiveParameter] string $json): ?array
    {
        for ($code = self::FIRST_STAND; $code <= self::LAST_STAND; ++$code) {
            $escape = \sprintf('\\u%04x', $code);
            // Every one of them is three bytes of UTF-8 that differ in the last.
            $stand = "\u{FDD0}";
            $stand[2] = \chr(0x90 + $code - self::FIRST_STAND);
            if (!str_contains($json, $stand) && stripos($json, $escape) === false) {
                $read = self::tree(self::nulsAs($json, $escape));

                return $read === null ? null : [self::restored($read[0], $stand)];
            }
        }

        return null;
    }

    /**
     * `json` with each escaped U+0000 written as `escape`. An escape is a run of backslashes of an
     * odd length before `u0000`: each pair of a run is an escaped backslash, and the run is read
     * whole, where a pattern that repeats the pair takes a frame of PCRE's stack for each and gives
     * up on a run of some thousands.
     */
    private static function nulsAs(
        #[SensitiveParameter]
        string $json,
        #[SensitiveParameter]
        string $escape,
    ): string {
        $written = '';
        $copied = 0;
        $at = 0;
        while (($run = strpos($json, '\\', $at)) !== false) {
            $length = strspn($json, '\\', $run);
            $at = $run + $length;
            if ($length % 2 === 1 && substr($json, $at, 5) === 'u0000') {
                $written .= substr($json, $copied, $at - 1 - $copied) . $escape;
                $at += 5;
                $copied = $at;
            }
        }

        return $written . substr($json, $copied);
    }

    /** `value` with each `stand` in a string or a name as U+0000. */
    private static function restored(
        #[SensitiveParameter]
        mixed $value,
        #[SensitiveParameter]
        string $stand,
    ): mixed {
        if (\is_string($value)) {
            return str_replace($stand, "\0", $value);
        }
        if (\is_array($value)) {
            return Lists::map(
                static fn(#[SensitiveParameter] mixed $item): mixed => self::restored($item, $stand),
                $value,
            );
        }
        if (!$value instanceof stdClass) {
            return $value;
        }
        $members = [];
        foreach (get_object_vars($value) as $name => $held) {
            $members[str_replace($stand, "\0", (string) $name)] = self::restored($held, $stand);
        }

        return (object) $members;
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
            if ($next instanceof stdClass) {
                $next = get_object_vars($next);
            }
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
