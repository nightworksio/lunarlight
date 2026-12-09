<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * What the IANA language subtag registry says, from the files in `data/`.
 *
 * Two files, so that a program that never validates a tag does not read every subtag there
 * is. Everything here but a code of ISO 639-1 is asked in lower case.
 *
 * @internal
 */
final class Registry
{
    /** @var array<string, array<string, list<string>>> the words of each line, by the kind of the line, by file */
    private static array $read = [];

    /** @var array<string, array<string, string>> what replaces each subtag, by kind */
    private static array $replacements = [];

    /** Whether `code` is a code of ISO 639-1, in any case. */
    public static function isIso6391(#[SensitiveParameter] string $code): bool
    {
        return \strlen($code) === 2 && \in_array(strtolower($code), self::words('canonical', 'iso-639-1'), true);
    }

    /** Whether `tag` was registered whole, before there were subtags. */
    public static function isGrandfathered(#[SensitiveParameter] string $tag): bool
    {
        return \in_array($tag, self::words('canonical', 'grandfathered'), true);
    }

    /** Whether `extlang` is an extended language of `language`. */
    public static function extends(#[SensitiveParameter] string $language, #[SensitiveParameter] string $extlang): bool
    {
        return \in_array($extlang, self::words('canonical', "extlang-{$language}"), true);
    }

    /**
     * Each deprecated subtag of this kind, or whole tag, and what replaces it.
     *
     * @return array<string, string>
     */
    private static function replacements(string $kind): array
    {
        if (!isset(self::$replacements[$kind])) {
            $replacements = [];
            foreach (self::words('canonical', $kind) as $word) {
                [$subtag, $replacement] = explode('=', $word);
                $replacements[$subtag] = $replacement;
            }
            self::$replacements[$kind] = $replacements;
        }

        return self::$replacements[$kind];
    }

    /** What replaces a deprecated `subtag` of this kind, or a whole tag. */
    public static function replacement(string $kind, #[SensitiveParameter] string $subtag): ?string
    {
        return self::replacements($kind)[$subtag] ?? null;
    }

    /** Whether there is a `subtag` of this kind. */
    public static function isRegistered(string $kind, #[SensitiveParameter] string $subtag): bool
    {
        if ($kind === 'language' && \strlen($subtag) === 3) {
            $holds = static fn(#[SensitiveParameter] string $bitmap): bool => self::holds($bitmap, $subtag);

            return Lists::any(self::words('subtags', 'language-3'), $holds);
        }

        return \in_array($subtag, self::words('subtags', $kind), true);
    }

    /**
     * Whether the bit of a word of three lower-case letters is set in `bitmap`: one bit for each word, in
     * alphabetical order, `aaa` first, and four to a hexadecimal digit, the first in its highest.
     */
    private static function holds(#[SensitiveParameter] string $bitmap, string $word): bool
    {
        $at = 0;
        foreach (str_split($word) as $letter) {
            $at = $at * 26 + \ord($letter) - \ord('a');
        }
        return (hexdec($bitmap[intdiv($at, 4)] ?? '0') & (8 >> $at % 4)) !== 0;
    }

    /** @return list<string> the words on the line of the file `name` that is about `kind` */
    private static function words(string $name, string $kind): array
    {
        if (!isset(self::$read[$name])) {
            $lines = [];
            foreach (explode("\n", Data::text($name)) as $line) {
                $words = explode(' ', $line);
                $lines[array_shift($words)] = $words;
            }
            self::$read[$name] = $lines;
        }

        return self::$read[$name][$kind] ?? [];
    }
}
