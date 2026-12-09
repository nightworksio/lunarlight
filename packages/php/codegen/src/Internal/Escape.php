<?php

declare(strict_types=1);

namespace Lunarlight\Codegen\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Codegen\Language;
use Lunarlight\Shown\Shown;
use SensitiveParameter;
use ValueError;

/**
 * Which characters are written as escapes, and how each language spells one.
 *
 * @internal
 */
final class Escape
{
    /**
     * The spaces of Unicode 16 (general category `Zs`) other than U+0020. Each shows as a space
     * and is not one, so a reader takes a text that holds one for another; written as escapes,
     * they are seen for what they are. Written out, as the Rust crate writes them.
     */
    private const array SPACES = [
        0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009,
        0x200A, 0x202F, 0x205F, 0x3000,
    ];

    /**
     * The characters of `text`, which must be UTF-8: the Rust crate takes text and nothing else.
     *
     * @return list<string>
     *
     * @throws ValueError where it is not UTF-8
     */
    public static function characters(#[SensitiveParameter] string $text): array
    {
        if (!Utf8::is($text)) {
            throw new ValueError('the text is not UTF-8');
        }

        return Pcre::pieces('//u', $text);
    }

    /**
     * Whether `character` is written as an escape wherever it stands: a control character
     * (U+0000 to U+001F and U+007F to U+009F), one that shows as nothing or ends a line without
     * being a line feed ({@see Shown::isInvisible()}), a space that is not U+0020, and, where only
     * ASCII is written, every character beyond it.
     */
    public static function hidden(#[SensitiveParameter] string $character, bool $ascii): bool
    {
        $code = Utf8::ord($character);

        return $code <= 0x1F
            || ($code >= 0x7F && $code <= 0x9F)
            || \in_array($code, self::SPACES, true)
            || Shown::isInvisible($character)
            || ($ascii && $code > 0x7F);
    }

    /**
     * `character` as `language` escapes it in a string: `\n`, `\r` and `\t` in every language,
     * and any other by its code point, in lower-case hexadecimal. Rust and PHP write `\u{…}`;
     * TypeScript and Python write `\x` up to U+00FF, then four digits after `\u`, and above the
     * basic plane TypeScript writes `\u{…}` and Python eight digits after `\U`.
     */
    public static function spell(Language $language, #[SensitiveParameter] string $character): string
    {
        $code = Utf8::ord($character);

        return match (true) {
            $character === "\n" => '\n',
            $character === "\r" => '\r',
            $character === "\t" => '\t',
            $language === Language::Rust || $language === Language::Php => \sprintf('\u{%x}', $code),
            $code <= 0xFF => \sprintf('\x%02x', $code),
            $code <= 0xFFFF => \sprintf('\u%04x', $code),
            $language === Language::Python => \sprintf('\U%08x', $code),
            default => \sprintf('\u{%x}', $code),
        };
    }

    /**
     * `character` in the text of a comment, which reads no escape: a tab as it is, any other
     * character {@see Escape::hidden()} finds as `language` would escape it in a string, so that it
     * is seen and does nothing, and every other character as itself.
     */
    public static function shown(Language $language, #[SensitiveParameter] string $character): string
    {
        return $character !== "\t" && self::hidden($character, false) ? self::spell($language, $character) : $character;
    }
}
