<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\PcreFailed;
use SensitiveParameter;

/**
 * Text as RFC 5545 escapes it in a value, and a content line as it folds one.
 *
 * A value ends at the end of its line, so a line break in a text, written as it is, ends the value
 * and starts a line the text chose: a title typed as `x\r\nATTENDEE:mailto:someone` invites
 * someone. RFC 5545 writes a line break in a text as `\n`, and `,` and `;`, which separate the
 * parts of some values, as `\,` and `\;`. Every other control character but the tab is no part of a
 * text RFC 5545 reads, so it is left out rather than written for a reader to trip on.
 */
final class Text
{
    /** The most octets of UTF-8 a written line holds, its line end not counted, as RFC 5545 asks. */
    public const int MOST_LINE_OCTETS = 75;

    /** Every control character RFC 5545 allows nowhere but the line breaks, which are each written as one. */
    private const string CONTROLS = '/[\x00-\x08\x0B\x0C\x0E-\x1F\x7F]/';

    /**
     * `text` as a TEXT value is written: `\` as `\\`, `;` as `\;`, `,` as `\,`, each line break,
     * `\r\n`, `\r` or `\n`, as `\n`, and every other control character but the tab left out.
     *
     * @throws PcreFailed
     */
    public static function escaped(#[SensitiveParameter] string $text): string
    {
        $text = strtr(self::lineBroken($text), ['\\' => '\\\\', ';' => '\\;', ',' => '\\,']);

        return str_replace("\n", '\n', $text);
    }

    /**
     * The text a TEXT value says: `\\`, `\;`, `\,`, and `\n` or `\N` as a line break. `\:` is a
     * colon, as writers that escape one mean it and as other readers take it. A backslash before
     * anything else, or at the end, is kept as it is written, as RFC 5545 gives it no other meaning.
     *
     * @throws PcreFailed
     */
    public static function unescaped(#[SensitiveParameter] string $value): string
    {
        return Pcre::replacedBy(
            '/\\\\(.?)/su',
            static fn(
                #[SensitiveParameter]
                array $found,
            ): string => match ($found[1]) {
                '\\', ';', ',', ':' => $found[1],
                'n', 'N' => "\n",
                default => '\\' . $found[1],
            },
            $value,
        );
    }

    /**
     * `line` folded as RFC 5545 folds a content line: broken before the character that would take a
     * piece past {@see Text::MOST_LINE_OCTETS} octets of UTF-8, each break a `\r\n` and a space,
     * which counts toward the piece it starts. A character is never cut in two.
     *
     * @throws PcreFailed
     */
    public static function fold(#[SensitiveParameter] string $line): string
    {
        $folded = '';
        $held = 0;
        foreach (Pcre::pieces('//u', $line) as $character) {
            if ($held + \strlen($character) > self::MOST_LINE_OCTETS) {
                $folded .= "\r\n ";
                $held = 1;
            }
            $folded .= $character;
            $held += \strlen($character);
        }

        return $folded;
    }

    /**
     * `text` with every control character but the tab and the line breaks left out, and each line
     * break, `\r\n`, `\r` or `\n`, as one `\n`.
     *
     * @internal
     *
     * @throws PcreFailed
     */
    public static function lineBroken(#[SensitiveParameter] string $text): string
    {
        return str_replace(["\r\n", "\r"], "\n", Pcre::replaced(self::CONTROLS, '', $text));
    }
}
