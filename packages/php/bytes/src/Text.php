<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * Text read as Unicode reads it: its white space is Unicode's White_Space, which PHP's
 * `trim()` and `\s` without `/u` are not, and it is quoted as the Rust engines quote it.
 *
 * @internal
 */
final class Text
{
    /** What Rust's `{:?}` writes as an escape in a string. */
    private const string ESCAPED = '/["\\\\\\p{Cc}\\p{Cf}\\p{Co}\\p{Cn}\\p{Zl}\\p{Zp}\\p{Grapheme_Extend}]|(?! '
        . ')\\p{Zs}/u';

    /**
     * `text`, which is UTF-8, without the white space of Unicode around it.
     *
     * The run at the end is tried only where a run starts. Tried at every character, a run that
     * does not reach the end is read again from each of its characters, which PCRE without its
     * JIT does on a long run of spaces in the middle, and its time grows with the square.
     *
     * @throws PcreFailed where it is no UTF-8
     */
    public static function trimmed(#[SensitiveParameter] string $text): string
    {
        return Pcre::replaced('/^\p{White_Space}++|(?<!\p{White_Space})\p{White_Space}++$/uD', '', $text);
    }

    /**
     * Whether `character` is one character of Unicode's white space, as Rust's
     * `char::is_whitespace` says. Bytes that are no UTF-8, or more than one character, are none,
     * so a reader of bytes that may not be UTF-8 asks it of each width a character can have.
     */
    public static function white(#[SensitiveParameter] string $character): bool
    {
        return preg_match('/\A\p{White_Space}\z/u', $character) === 1;
    }

    /**
     * The words of `text`, which is UTF-8, between runs of the white space of Unicode.
     *
     * @return list<string>
     *
     * @throws PcreFailed where it is no UTF-8
     */
    public static function words(#[SensitiveParameter] string $text): array
    {
        return Pcre::pieces('/\p{White_Space}+/u', $text);
    }

    /**
     * What stands before the first `separator` in `text` and what stands after it, or nothing
     * where it is not there.
     *
     * @return ?array{string, string}
     */
    public static function cut(#[SensitiveParameter] string $text, string $separator): ?array
    {
        $at = strpos($text, $separator);

        return $at === false ? null : [substr($text, 0, $at), substr($text, $at + \strlen($separator))];
    }

    /**
     * `text` quoted as the Rust engines quote a text in a message, which is as Rust's `{:?}`
     * writes a string: a piece that is not UTF-8 is U+FFFD, and a character that is a control, a
     * format, private, unassigned, a space other than U+0020, a separator of lines or paragraphs,
     * or one that extends the grapheme before it is its escape, such as `\u{1}`. A message of a
     * package says what it refuses in the words every language says it in.
     *
     * It is not `Lunarlight\Shown\Shown::value`, which writes a value for a log or a terminal as
     * Rust's `escape_default` does, unquoted and by other rules.
     */
    public static function debugQuoted(#[SensitiveParameter] string $text): string
    {
        return '"' . Pcre::replacedBy(self::ESCAPED, self::escape(...), Utf8::lossy($text)) . '"';
    }

    /** @param array<int|string, string> $character */
    private static function escape(#[SensitiveParameter] array $character): string
    {
        return match ($character[0]) {
            '"' => '\\"',
            '\\' => '\\\\',
            "\t" => '\\t',
            "\n" => '\\n',
            "\r" => '\\r',
            "\0" => '\\0',
            default => \sprintf('\\u{%x}', Utf8::ord($character[0])),
        };
    }
}
