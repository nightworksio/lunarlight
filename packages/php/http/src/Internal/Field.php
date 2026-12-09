<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use SensitiveParameter;

/**
 * The pieces RFC 9110 builds a field's grammar from (section 5.6): tokens and quoted strings, read
 * the same way for every field made of them, as the Rust crate's `field` module reads them.
 *
 * @internal
 */
final class Field
{
    /** A token (section 5.6.2), from where a match starts. */
    public const string TOKEN = "/\\G[!#$%&'*+\\-.^_`|~0-9A-Za-z]+/";

    /** The token at `at` of `text`, and `at` moved past it; null, and `at` where it was, where none is. */
    public static function token(#[SensitiveParameter] string $text, int &$at): ?string
    {
        if (preg_match(self::TOKEN, $text, $token, 0, $at) !== 1) {
            return null;
        }
        $at += \strlen($token[0]);

        return $token[0];
    }

    /**
     * The rest of a quoted string at `at` of `text`, after its opening quote, with each escaped
     * character taken as itself (section 5.6.4), and `at` moved past its closing quote. Null where
     * it is not closed, or holds a control character other than a tab: what is not whole is not
     * read.
     */
    public static function quoted(#[SensitiveParameter] string $text, int &$at): ?string
    {
        // The closing quote is found a run at a time, an escape and the byte it escapes as one, so a
        // long string costs no stack, as a pattern that repeats a group would.
        $end = $at;
        $length = \strlen($text);
        while (true) {
            $end += strcspn($text, '"\\', $end);
            if ($end >= $length) {
                return null;
            }
            if ($text[$end] === '"') {
                break;
            }
            $end += 2;
        }
        $value = preg_replace('/\\\\(.)/su', '$1', substr($text, $at, $end - $at));
        if ($value === null || preg_match('/[^\P{Cc}\t]/u', $value) !== 0) {
            return null;
        }
        $at = $end + 1;

        return $value;
    }

    /**
     * The value of the parameter `name` among `parameters`, each a name in lower case and its
     * value, whatever the case of `name`, as the first that names it holds it.
     *
     * @template V
     *
     * @param list<array{string, V}> $parameters
     *
     * @return ?V
     */
    public static function parameter(#[SensitiveParameter] array $parameters, string $name): mixed
    {
        $name = strtolower($name);
        foreach ($parameters as [$held, $value]) {
            if ($held === $name) {
                return $value;
            }
        }

        return null;
    }
}
