<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * What CLDR calls a language, in English and in that language, and the language a name is of,
 * from `data/names.txt`, whose lines the data README describes.
 *
 * @internal
 */
final class Names
{
    /** @var array<string, string>|null the key of each name, by the name as it is folded */
    private static ?array $named = null;

    /** @var array<string, string>|null what each character but ASCII folds to, where that is other characters */
    private static ?array $fold = null;

    /** What CLDR calls the language of `tag` in English. */
    public static function english(Tag $tag): ?string
    {
        return self::name('english', $tag);
    }

    /** What CLDR calls the language of `tag` in that language. */
    public static function own(Tag $tag): ?string
    {
        return self::name('own', $tag);
    }

    /**
     * The key of the language `name` is the English or the own name of, matched as it is folded.
     * Bytes that are not UTF-8 name none.
     */
    public static function named(#[SensitiveParameter] string $name): ?string
    {
        if (!Utf8::is($name)) {
            return null;
        }
        if (self::$named === null) {
            self::$named = [];
            $keys = explode(' ', Cldr::line('names', 'keys'));
            foreach (['english', 'own'] as $kind) {
                foreach (explode('|', Cldr::line('names', $kind)) as $at => $held) {
                    if ($held !== '') {
                        self::$named[self::folded($held)] = $keys[$at];
                    }
                }
            }
        }
        $folded = self::folded($name);

        return $folded === '' ? null : self::$named[$folded] ?? null;
    }

    /**
     * The name of the kind of the longest form of `tag` that has one: its language with its
     * script and region, with its region, with its script, and alone, once it is canonical.
     */
    private static function name(string $kind, Tag $tag): ?string
    {
        $tag = $tag->canonical();
        $language = $tag->language();
        if ($language === null) {
            return null;
        }
        [$script, $region] = [$tag->script(), $tag->region()];
        $keys = explode(' ', Cldr::line('names', 'keys'));
        $names = explode('|', Cldr::line('names', $kind));
        foreach ([[$script, $region], [null, $region], [$script, null], [null, null]] as $form) {
            $parts = Lists::filter(
                [$language, ...$form],
                static fn(#[SensitiveParameter] ?string $part): bool => $part !== null,
            );
            $key = implode('-', $parts);
            $at = array_search($key, $keys, true);
            if (\is_int($at) && ($names[$at] ?? '') !== '') {
                return $names[$at];
            }
        }

        return null;
    }

    /**
     * `text`, which is UTF-8, with its ASCII letters in lower case and every other character
     * folded as the table says, or kept where the table does not hold it.
     */
    private static function folded(#[SensitiveParameter] string $text): string
    {
        if (self::$fold === null) {
            self::$fold = [];
            foreach (explode(' ', Cldr::line('names', 'fold')) as $word) {
                [$character, $folded] = explode('=', $word, 2) + [1 => ''];
                self::$fold[$character] = $folded;
            }
        }
        $folded = '';
        foreach (Pcre::pieces('//u', $text) as $character) {
            $folded .= \strlen($character) === 1 ? strtolower($character) : self::$fold[$character] ?? $character;
        }

        return $folded;
    }
}
