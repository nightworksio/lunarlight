<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * How a new scalar and a new key are written, so that each reads back as itself, as the Rust
 * crate's edit writes them.
 *
 * A value is written in the style the value it replaces was written in where that style can hold
 * it. Text is written plainly only where the core schema reads it back as the same text and no
 * reader could take it for anything else; in single quotes where it holds no line break and
 * nothing that does not print; and in double quotes, which hold anything, otherwise. The rules are
 * a little stricter than YAML's own, so that a reader of YAML 1.1, which breaks lines at more
 * characters, reads the same text.
 *
 * @internal
 */
final class Spell
{
    /**
     * The characters that stand in a line as themselves in every reader: what YAML prints, but for
     * `U+0085`, `U+2028` and `U+2029`, which end a line in YAML 1.1, and the byte order mark.
     */
    private const string STANDS = '/^[\t\x{20}-\x{7E}\x{A0}-\x{2027}\x{202A}-\x{D7FF}\x{E000}-\x{FEFE}'
        . '\x{FF00}-\x{FFFD}\x{10000}-\x{10FFFF}]*$/Du';

    /** The characters that cannot start a plain scalar, as YAML's indicators. */
    private const string INDICATORS = "-?:,[]{}#&*!|>'\"%@`";

    /** The escapes YAML writes for the characters it names. */
    private const array ESCAPES = [
        '"' => '\\"', '\\' => '\\\\', "\0" => '\\0', "\x07" => '\\a', "\x08" => '\\b', "\t" => '\\t',
        "\n" => '\\n', "\x0B" => '\\v', "\x0C" => '\\f', "\r" => '\\r', "\x1B" => '\\e',
    ];

    /**
     * `value` as it is written where a scalar written in `old` stood, or under a new key where
     * there was none. `flow` says the scalar stands inside a flow collection, where `,`, `[`, `]`,
     * `{` and `}` end a plain one.
     */
    public static function scalar(
        #[SensitiveParameter]
        bool|int|string|null $value,
        #[SensitiveParameter]
        ?string $old,
        bool $flow,
    ): string {
        return match (true) {
            $value === null => 'null',
            $value === true => 'true',
            $value === false => 'false',
            \is_int($value) => (string) $value,
            $old === 'double' => self::double($value),
            $old === 'single' && self::singleFits($value) => self::single($value),
            self::plainFits($value, $flow) => $value,
            self::singleFits($value) => self::single($value),
            default => self::double($value),
        };
    }

    /** `name` as a key of a block mapping is written: plainly where it reads back as itself. */
    public static function key(#[SensitiveParameter] string $name): string
    {
        return match (true) {
            $name !== '<<' && self::plainFits($name, false) => $name,
            self::singleFits($name) => self::single($name),
            default => self::double($name),
        };
    }

    /** Whether every character of `text` stands as itself in a line. */
    public static function stands(#[SensitiveParameter] string $text): bool
    {
        return preg_match(self::STANDS, $text) === 1;
    }

    /** Whether `text` can be written between single quotes: every character stands as itself. */
    private static function singleFits(#[SensitiveParameter] string $text): bool
    {
        return self::stands($text);
    }

    /**
     * Whether `text` can be written plainly: the core schema reads it as text; it starts with no
     * indicator and no space, ends with no space and no `:`, holds no tab, no `: `, no ` #` and
     * nothing that does not stand as itself, and is no document marker. Inside a flow collection
     * it holds none of `,[]{}:` either.
     */
    private static function plainFits(#[SensitiveParameter] string $text, bool $flow): bool
    {
        return $text !== ''
            && Scalar::held($text, Style::Plain) === ['string', $text]
            && !str_contains(self::INDICATORS . ' ', $text[0])
            && !str_ends_with($text, ' ')
            && !str_ends_with($text, ':')
            && !str_contains($text, "\t")
            && !str_contains($text, ': ')
            && !str_contains($text, ' #')
            && !str_starts_with($text, '...')
            && self::singleFits($text)
            && !($flow && strpbrk($text, ',[]{}:') !== false);
    }

    /** `text` between single quotes, each quote in it written twice. */
    private static function single(#[SensitiveParameter] string $text): string
    {
        return "'" . str_replace("'", "''", $text) . "'";
    }

    /**
     * `text` between double quotes, with `"` and `\` escaped, and every character that does not
     * stand as itself, the tab among them, written as YAML's escape for it.
     */
    private static function double(#[SensitiveParameter] string $text): string
    {
        $written = '"';
        foreach (mb_str_split($text, 1, 'UTF-8') as $character) {
            $code = mb_ord($character, 'UTF-8');
            $written .= match (true) {
                isset(self::ESCAPES[$character]) => self::ESCAPES[$character],
                preg_match(self::STANDS, $character) === 1 => $character,
                $code <= 0x9F => \sprintf('\\x%02x', $code),
                default => \sprintf('\\u%04x', $code),
            };
        }

        return $written . '"';
    }
}
