<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * What CLDR says of each locale, from `data/locales.txt`. `data/README.md` says what its lines
 * hold.
 *
 * @internal
 */
final class Locales
{
    /**
     * What the first line of this `kind` that is about the locale says of it. One about its region
     * goes before one about its language.
     */
    public static function find(string $kind, Tag $locale): ?string
    {
        foreach (self::candidates($locale->canonical()) as $tag) {
            foreach (self::lines($kind) as [$tags, $rest]) {
                if (self::has($tags, $tag)) {
                    return $rest;
                }
            }
        }

        return null;
    }

    /** Whether the locale is written from right to left. */
    public static function isRtl(Tag $locale): bool
    {
        $locale = $locale->canonical();
        $script = $locale->script();
        $is = static fn(string $kind, #[SensitiveParameter] string $tag): bool => Lists::any(
            self::lines($kind),
            static fn(#[SensitiveParameter] array $line): bool => self::has($line[0], $tag),
        );
        if ($script !== null) {
            return $is('rtl-script', strtolower($script));
        }
        [$region, $language] = self::candidates($locale);

        return $is('rtl', $region) || ($is('rtl', $language) && !$is('ltr', $region));
    }

    /**
     * The first field after `kind` on each of its lines, and the rest of the line.
     *
     * @return list<array{string, string}>
     */
    private static function lines(string $kind): array
    {
        $lines = [];
        foreach (Data::lines('locales.txt') as $line) {
            if (str_starts_with($line, "{$kind};")) {
                $fields = explode(';', substr($line, \strlen($kind) + 1), 2);
                $lines[] = [$fields[0], $fields[1] ?? ''];
            }
        }

        return $lines;
    }

    private static function has(string $words, string $word): bool
    {
        return \in_array($word, explode(' ', $words), true);
    }

    /**
     * What to look for a locale as: with its region, and without.
     *
     * @return array{string, string}
     */
    private static function candidates(Tag $locale): array
    {
        $language = $locale->language() ?? '';

        return [strtolower("{$language}-{$locale->region()}"), $language];
    }
}
