<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use SensitiveParameter;

/**
 * The subtags a tag leaves out, which CLDR finds likely (UTS #35, Likely Subtags), and the
 * canonical form of UTS #35 (its Annex C) it starts from.
 *
 * That canonical form is not the one of RFC 5646 that {@see Tag::canonical()} gives. CLDR also
 * replaces a code of three letters where one of two exists (`eng` is `en`), an individual
 * language by its macrolanguage (`cmn` is `zh`), and a legacy one by what it meant (`sh` is
 * `sr-Latn`).
 *
 * @internal
 */
final class Likely
{
    /**
     * The most times rules are applied to one tag. CLDR's rules end before it: a tag that a rule
     * matches in every subtag it can have takes fourteen, which a test holds. It is there so that
     * no data can make a tag loop.
     */
    private const int ROUNDS = 16;

    /** @throws TagError as {@see Tag::maximize()} */
    public static function maximize(Tag $tag): Tag
    {
        return self::maximized(self::canonical($tag))->tag();
    }

    /** @throws TagError as {@see Tag::minimize()} */
    public static function minimize(Tag $tag): Tag
    {
        $max = self::maximized(self::canonical($tag));
        foreach ([[null, null], [null, $max->region], [$max->script, null]] as [$script, $region]) {
            $trial = new LanguageId($max->language, $script, $region);
            // A part of a canonical tag is canonical, so the trial is only looked up.
            if (self::filled($trial)?->same($max) === true) {
                return $trial->with($max->variants, $max->rest)->tag();
            }
        }

        return $max->tag();
    }

    /**
     * The parts of `tag` in CLDR's canonical form.
     *
     * A whole tag that is no languageId, such as `i-klingon`, is replaced first. A first
     * subtag of four letters is a script. Then the first rule whose subtags the tag has is
     * applied, and again, until no rule is left. What a tag holds after its variants is kept
     * as it is written.
     *
     * @throws TagError of {@see Fault::Unregistered} for an extended language that is not one of
     *                  the tag's language, of {@see Fault::Malformed} for a script after a first
     *                  subtag of four letters, and of {@see Fault::TooLong} where `und-` before
     *                  it makes the tag too long
     */
    public static function canonical(Tag $tag): LanguageId
    {
        $replacement = Cldr::legacy(strtolower((string) $tag));
        $tag = $replacement === null ? $tag->regular() : Tag::read($replacement);
        if (\strlen($tag->language() ?? '') === 4) {
            $tag = Tag::read("und-{$tag}");
        }
        $id = LanguageId::of($tag);
        $left = self::ROUNDS;
        while (
            ($next = self::replaced($id)) !== null
            && (
                // @infection-ignore-all equivalent: CLDR's rules end before the bound, which is there
                // for other data
                $left-- > 0
            )
        ) {
            $id = $next;
        }

        return $id;
    }

    /**
     * `id`, which is canonical, with the subtags it leaves out filled in.
     *
     * @throws TagError of {@see Fault::NoLikelySubtags} where CLDR has none of them
     */
    private static function maximized(LanguageId $id): LanguageId
    {
        return self::filled($id) ?? throw new TagError(Fault::NoLikelySubtags, $id->language ?? 'und');
    }

    /**
     * `id`, which is canonical, with the subtags it leaves out filled in from the first of its
     * language with its script and region, with its script, with its region, and alone, that
     * CLDR has, or null where it has none of them.
     *
     * CLDR's likely language for a key is the key's own, except where the key's is `und`.
     */
    private static function filled(LanguageId $id): ?LanguageId
    {
        $script = $id->script === 'Zzzz' ? null : $id->script;
        $region = $id->region === 'ZZ' ? null : $id->region;
        if ($id->language !== null && $script !== null && $region !== null) {
            return new LanguageId($id->language, $script, $region, $id->variants, $id->rest);
        }
        $language = $id->language ?? 'und';
        $found = null;
        // A part that is not there leaves an empty subtag in the key, which no key of CLDR has, so
        // that lookup finds nothing, and those left are asked in the order CLDR gives them.
        foreach ([[$script, $region], [$script], [$region], []] as $lookup) {
            $found = Cldr::likely(implode('-', [$language, ...$lookup]));
            if ($found !== null) {
                break;
            }
        }
        if ($found === null) {
            return null;
        }

        return new LanguageId(
            $found[0],
            $script ?? $found[1],
            $region ?? $found[2],
            $id->variants,
            $id->rest,
        );
    }

    /** `id` with the first rule that matches it applied, or null if none does. */
    private static function replaced(LanguageId $id): ?LanguageId
    {
        $rule = self::first($id);
        if ($rule === null) {
            return null;
        }
        [$typed, $replacement] = $rule;
        $fields = array_column($typed, 0);
        $choices = explode(',', $replacement);
        // A region that was split takes the one where the language is most likely spoken, when
        // it is one of them (the Territory Exception).
        $likely = 'und-' . self::likelyRegion($id);
        $with = LanguageId::of(Tag::read(\in_array($likely, $choices, true) ? $likely : $choices[0]));
        $field = static fn(
            #[SensitiveParameter]
            string $field,
            #[SensitiveParameter]
            ?string $source,
            #[SensitiveParameter]
            ?string $with,
        ): ?string => \in_array($field, $fields, true)
            ? $with
            : $source ?? $with;
        // A variant is never spelled as a language, a script or a region is, so the variants
        // the rule matched are those of its subtags the tag's variants hold. Only a rule of
        // variants puts variants in, which a test holds.
        $variants = array_unique([...array_diff($id->variants, array_column($typed, 1)), ...$with->variants]);
        sort($variants, SORT_STRING);

        return new LanguageId(
            $field('language', $id->language, $with->language),
            $field('script', $id->script, $with->script),
            $field('region', $id->region, $with->region),
            $variants,
            $id->rest,
        );
    }

    /**
     * The first rule that matches `id`, with the subtags of its type, in the order of UTS #35:
     * a rule with more subtags first, then one with a language, a script, a region, and the
     * variants in alphabetical order.
     *
     * No rule has more than two subtags, which the data's generator holds, so the pairs of the
     * tag's subtags are asked for and then each one alone. Taken in the order of the tag's
     * subtags, that is the order of the rules.
     *
     * @return array{list<array{string, string}>, string}|null
     */
    private static function first(LanguageId $id): ?array
    {
        $subtags = $id->subtags();
        $chosen = [];
        $others = $subtags;
        while ($others !== []) {
            $one = array_shift($others);
            foreach ($others as $other) {
                $chosen[] = [$one, $other];
            }
        }
        foreach ($subtags as $subtag) {
            $chosen[] = [$subtag];
        }
        foreach ($chosen as $typed) {
            $key = $typed[0][0] === 'language' ? [] : ['und'];
            foreach ($typed as [, $subtag]) {
                $key[] = $subtag;
            }
            $replacement = Cldr::rule(strtolower(implode('-', $key)));
            if ($replacement !== null) {
                return [$typed, $replacement];
            }
        }

        return null;
    }

    /** The region CLDR finds likely for the language and script of `id`, or none. */
    private static function likelyRegion(#[SensitiveParameter] LanguageId $id): ?string
    {
        $language = $id->language ?? 'und';
        $found = $id->script === null ? null : Cldr::likely("{$language}-{$id->script}");

        return ($found ?? Cldr::likely($language))[2] ?? null;
    }
}
