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
        // A newline, escaped or not, is a control character, and refused whichever way it is read.
        if (preg_match('/\G((?:[^"\\\\]|\\\\.)*)"/u', $text, $found, 0, $at) !== 1) {
            return null;
        }
        $value = preg_replace('/\\\\(.)/su', '$1', $found[1]) ?? '';
        if (preg_match('/[^\P{Cc}\t]/u', $value) === 1) {
            return null;
        }
        $at += \strlen($found[0]);

        return $value;
    }
}
