<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use Lunarlight\Bytes\Lists;
use Lunarlight\Locale\Internal\Registry;
use Lunarlight\Locale\Internal\Subtags;
use SensitiveParameter;

/**
 * The tags that match the languages someone asked for (RFC 4647), and where to look for a text.
 */
final class Languages
{
    /**
     * Whether `code` is a code of ISO 639-1, the two-letter codes of languages, in any case: `nl`
     * and `NL` are, and `nld` and `nl-BE` are not.
     *
     * The deprecated codes `iw`, `in`, `ji`, `jw` and `mo` are not, though {@see Tag::canonical()}
     * reads each as its successor (`he`, `id`, `yi`, `jv` and `ro`), nor is `bh`, which the
     * registry replaces with a collection, nor `sh`, which ISO 639-1 withdrew and the registry
     * keeps without marking it.
     */
    public static function isIso6391(#[SensitiveParameter] string $code): bool
    {
        return Registry::isIso6391($code);
    }

    /**
     * The available tags that any of the ranges matches, in the order of the ranges.
     *
     * @param list<Range> $ranges
     * @param list<Tag> $available
     *
     * @return list<Tag>
     */
    public static function filter(#[SensitiveParameter] array $ranges, #[SensitiveParameter] array $available): array
    {
        $matched = [];
        foreach ($ranges as $range) {
            foreach ($available as $at => $tag) {
                if ($range->matches($tag)) {
                    $matched[] = $tag;
                    unset($available[$at]);
                }
            }
        }

        return $matched;
    }

    /**
     * The one available tag that is best for someone who asks for `ranges`, their first choice
     * first (RFC 4647, 3.4).
     *
     * Each range is tried in full and then without its last subtags, before the next range is:
     * `nl-BE` is answered with `nl`, and never with `nl-NL`. A deprecated tag and its successor
     * find each other. A range that starts with `*` names no language, so it chooses none.
     * Null is for the caller to answer, with its default language.
     *
     * @param list<Range> $ranges
     * @param array<Tag> $available
     */
    public static function lookup(#[SensitiveParameter] array $ranges, #[SensitiveParameter] array $available): ?Tag
    {
        // The canonical form goes first, because it is the more specific of the two: `zh-yue-HK`
        // is `yue-HK`. As it is written it may still find `zh`.
        $canonical = Lists::map(static fn(Tag $tag): string => (string) $tag->canonical(), $available);
        $written = Lists::map(strval(...), $available);
        foreach ($ranges as $range) {
            $at = self::nearest($range->canonical(), $canonical) ?? self::nearest((string) $range, $written);
            if ($at !== null) {
                return $available[$at];
            }
        }

        return null;
    }

    /**
     * The tags to look for, most specific first: each of `tags`, followed by what is left of it
     * as subtags are dropped from its end (RFC 4647, 3.4). `nl-BE` falls back to `nl`; put the
     * language everything is written in last. No tag is there twice.
     *
     * A shorter tag is not always one its reader can use: what is written in `zh` is mostly in
     * another script than `zh-Hant`.
     *
     * @param list<Tag> $tags
     *
     * @return list<Tag>
     */
    public static function fallbacks(#[SensitiveParameter] array $tags): array
    {
        $fallbacks = [];
        foreach ($tags as $tag) {
            // What is left of a tag is a tag: a subtag is dropped whole, and what would end in
            // the letter of an extension or in an `x` is passed over.
            foreach (self::shortened((string) $tag) as $text) {
                $fallback = Tag::read($text);
                $fallbacks[(string) $fallback] = $fallback;
            }
        }

        return array_values($fallbacks);
    }

    /**
     * `text`, and what is left of it each time a subtag is dropped. What ends in the letter or
     * digit of an extension, or in an `x`, is passed over, because that says nothing by itself.
     *
     * @return list<string>
     */
    public static function shortened(#[SensitiveParameter] string $text): array
    {
        $shortened = [$text];
        for ($end = \strlen($text) - 1; $end >= 0; $end--) {
            if ($text[$end] !== '-') {
                continue;
            }
            $rest = substr($text, 0, $end);
            $last = strrpos($rest, '-');
            if (!Subtags::singleton($last === false ? $rest : substr($rest, $last + 1))) {
                $shortened[] = $rest;
            }
        }

        return $shortened;
    }

    /**
     * Where the tag is that is `range`, or the most that is left of it.
     *
     * @param array<string> $tags
     */
    private static function nearest(
        #[SensitiveParameter]
        string $range,
        #[SensitiveParameter]
        array $tags,
    ): int|string|null {
        foreach (self::shortened($range) as $text) {
            $at = array_search($text, $tags, true);
            if ($at !== false) {
                return $at;
            }
        }

        return null;
    }
}
