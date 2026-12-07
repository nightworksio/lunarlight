<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * A text written as Rust's `str::escape_debug` writes it, as a reason quotes a word or a
 * complaint: a quote, a backslash, a control character, a format, private or unassigned
 * character, a separator of lines or paragraphs, a space other than U+0020, and a first
 * character that extends the grapheme before it, each as its escape.
 *
 * @internal
 */
final class Quoted
{
    /** What Rust's `escape_debug` writes as an escape. */
    private const string ESCAPED = '/^\p{Grapheme_Extend}|["\'\\\\\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}]|(?! )\p{Zs}/u';

    public static function escaped(#[SensitiveParameter] string $text): string
    {
        return Pcre::replacedBy(self::ESCAPED, self::escape(...), Utf8::lossy($text));
    }

    /** @param array<int|string, string> $character */
    private static function escape(#[SensitiveParameter] array $character): string
    {
        return match ($character[0]) {
            '"', "'", '\\' => "\\{$character[0]}",
            "\t" => '\t',
            "\n" => '\n',
            "\r" => '\r',
            "\0" => '\0',
            default => \sprintf('\u{%x}', Utf8::ord($character[0])),
        };
    }
}
