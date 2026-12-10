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

    /** The noncharacter that starts the two characters that stand for U+0000 in a name. */
    private const string STAND = "\u{FDD0}";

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
     * A name that starts with U+0000, which `json_decode` takes into no object, is read with two
     * characters that no string or name of the text holds side by side standing for each U+0000,
     * and each is put back once the text is read: into a value's string, and into an object's name,
     * which PHP holds where it is not made by `json_decode`.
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
     * The value of `json`, which has a name starting with U+0000 in it, each U+0000 read as two
     * characters that no string or name of the text holds side by side, and put back.
     *
     * The two are U+FDD0, a noncharacter, and the first character that follows it nowhere in the
     * text's strings and names, which are read first into arrays, where a name may start with
     * U+0000. Two different characters cannot overlap themselves, nor make the pair with a
     * character beside them, so each pair the value holds is one that stood for U+0000. Only a text
     * whose U+FDD0 is followed by every character there is, some million of them, has no such pair,
     * and is not read.
     *
     * @return ?array{mixed}
     */
    private static function withNul(#[SensitiveParameter] string $json): ?array
    {
        $plain = json_decode($json, true, self::DEPTH);
        if (json_last_error() !== JSON_ERROR_NONE) {
            return null;
        }
        $after = self::following(self::texts($plain));
        $code = self::firstNotIn($after);
        if ($code === null) {
            return null;
        }
        // A character past U+FFFF is escaped as its two surrogates.
        $past = $code - 0x10000;
        $escape = '\\ufdd0' . ($past < 0
            ? \sprintf('\\u%04x', $code)
            : \sprintf('\\u%04x\\u%04x', 0xD800 + ($past >> 10), 0xDC00 + ($past & 0x3FF)));
        $read = self::tree(self::nulsAs($json, $escape));

        return $read === null ? null : [self::restored($read[0], self::STAND . Utf8::chr($code))];
    }

    /**
     * Every string and name `value` holds, each after a U+0000, which no pair holds. The values
     * are walked with a list of their own, so that no depth reaches the stack.
     */
    private static function texts(#[SensitiveParameter] mixed $value): string
    {
        $texts = '';
        $left = [$value];
        while ($left !== []) {
            $next = array_pop($left);
            if (\is_string($next)) {
                $texts .= "\0{$next}";
            } elseif (\is_array($next)) {
                foreach ($next as $name => $inner) {
                    $texts .= "\0{$name}";
                    $left[] = $inner;
                }
            }
        }

        return $texts;
    }

    /**
     * Each character that follows a U+FDD0 in `texts`, as a key.
     *
     * @return array<string, true>
     */
    private static function following(#[SensitiveParameter] string $texts): array
    {
        $after = [];
        $at = 0;
        while (($found = strpos($texts, self::STAND, $at)) !== false) {
            $at = $found + \strlen(self::STAND);
            $lead = \ord($texts[$at] ?? "\0");
            $length = match (true) {
                $lead >= 0xF0 => 4,
                $lead >= 0xE0 => 3,
                $lead >= 0xC0 => 2,
                default => 1,
            };
            $after[substr($texts, $at, $length)] = true;
        }

        return $after;
    }

    /**
     * The first character, from U+FDD1 on and then from U+0001, that is neither U+FDD0, a
     * surrogate, nor one of `taken`; only `taken` and one more are looked at.
     *
     * @param array<string, true> $taken
     */
    private static function firstNotIn(
        #[SensitiveParameter]
        array $taken,
    ): ?int {
        foreach ([[0xFDD1, 0x10FFFF], [0x1, 0xFDCF]] as [$from, $to]) {
            for ($code = $from; $code <= $to; ++$code) {
                if (($code < 0xD800 || $code > 0xDFFF) && !isset($taken[Utf8::chr($code)])) {
                    return $code;
                }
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
