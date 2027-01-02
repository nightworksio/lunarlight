// The subtags a tag leaves out, which CLDR finds likely (UTS #35, Likely Subtags), and the canonical
// form of UTS #35 (its Annex C) it starts from.
//
// That canonical form is not the one of RFC 5646 that `Tag.canonical` gives. CLDR also replaces a
// code of three letters where one of two exists (`eng` is `en`), an individual language by its
// macrolanguage (`cmn` is `zh`), and a legacy one by what it meant (`sh` is `sr-Latn`).
import { append, byUnits, lower as lowered } from '@nightworksio/lunarlight-shared';

import { legacy, likely, rule } from './cldr.ts';
import { TagError } from './error.ts';
import { extendsWith } from './registry.ts';
import { Tag } from './tag.ts';

/**
 * The most times rules are applied to one tag. CLDR's rules end well before it, and a test holds
 * that: it is there so that no data can make a tag loop.
 */
const MOST_ROUNDS = 16;

/** Which part of a languageId a subtag is. */
type Field = 'language' | 'script' | 'region' | 'variant';

/** A tag as UTS #35 takes it apart: its language, script, region and variants, and what follows. */
export interface Id {
    /** The language, which is none for `und`. */
    readonly language: string | undefined;
    readonly script: string | undefined;
    readonly region: string | undefined;
    /** In alphabetical order, each once. */
    readonly variants: readonly string[];
    /** The extensions and what is for private use, as they are written. */
    readonly rest: string | undefined;
}

/** An id with its likely subtags: a language among them, `und` where CLDR finds none likely. */
type Maximal = Id & { readonly language: string };

/** @throws {@link TagError} as {@link Tag.maximize}. */
export function maximize(tag: Tag): Tag {
    return written(maximized(canonical(tag)));
}

/** @throws {@link TagError} as {@link Tag.minimize}. */
export function minimize(tag: Tag): Tag {
    const max = maximized(canonical(tag));
    const trials: [string | undefined, string | undefined][] = [
        [undefined, undefined],
        [undefined, max.region],
        [max.script, undefined],
    ];
    for (const [script, region] of trials) {
        const trial: Maximal = { ...max, script, region };
        // A part of a canonical tag is canonical, so the trial is only looked up.
        if (same(found(trial), max)) {
            return written(trial);
        }
    }
    return written(max);
}

/**
 * The parts of `tag` in CLDR's canonical form.
 *
 * A whole tag that is no languageId, such as `i-klingon`, is replaced first. A first subtag of four
 * letters is a script. Then the first rule whose subtags the tag has is applied, and again, until
 * no rule is left. What a tag holds after its variants is kept as it is written.
 *
 * @throws {@link TagError} of kind `unregistered` for an extended language that is not one of the
 *   tag's language, `malformed` for a script after a first subtag of four letters, and `too_long`
 *   where `und-` before it makes the tag too long.
 */
export function canonical(tag: Tag): Id {
    const replacement = legacy(lowered(tag.text));
    let read = replacement === undefined ? tag.regular() : Tag.parse(replacement);
    if (read.language?.length === 4) {
        read = Tag.parse(`und-${read.text}`);
    }
    // A tag no rule matches stays as it is, so the rounds after the last rule change nothing.
    return Array.from({ length: MOST_ROUNDS }).reduce<Id>(
        (id) => replaced(id) ?? id,
        partsOf(read),
    );
}

/**
 * `id`, which is canonical, with the subtags it leaves out filled in from the first of its language
 * with its script and region, with its script, with its region, and alone, that CLDR has.
 *
 * @throws {@link TagError} of kind `no_likely_subtags` where CLDR has none of them.
 */
export function maximized(id: Id): Maximal {
    const script = id.script === 'Zzzz' ? undefined : id.script;
    const region = id.region === 'ZZ' ? undefined : id.region;
    if (id.language !== undefined && script !== undefined && region !== undefined) {
        return { ...id, language: id.language, script, region };
    }
    const language = id.language ?? 'und';
    const lookups = [[script, region], [script, undefined], [undefined, region], []];
    for (const lookup of lookups) {
        const key = [language, ...lookup].filter((part) => part !== undefined).join('-');
        const match = likely(key);
        if (match !== undefined) {
            return {
                ...id,
                // `und` is written as no language is.
                language: id.language ?? match.language,
                script: script ?? match.script,
                region: region ?? match.region,
            };
        }
    }
    throw new TagError('no_likely_subtags', language);
}

/** What `id` maximizes to, or none where CLDR has nothing for it. */
function found(id: Id): Id | undefined {
    try {
        return maximized(id);
    } catch {
        return undefined;
    }
}

/**
 * Whether `one`, maximized from a trial of `other`'s language, has the script and region of `other`.
 * Maximizing keeps a language that is there, so the language is the same.
 */
function same(one: Id | undefined, other: Id): boolean {
    return one !== undefined && one.script === other.script && one.region === other.region;
}

/**
 * The parts of `tag`, which the grammar reads. An extended language is the language itself (RFC
 * 5646, 4.5, step 3): `zh-yue` is `yue`.
 *
 * @throws {@link TagError} of kind `unregistered` for an extended language that is not one of the
 *   tag's language.
 */
function partsOf(tag: Tag): Id {
    let language = tag.language ?? 'und';
    const extlang = tag.extlang;
    if (extlang !== undefined) {
        if (!extendsWith(language, extlang)) {
            throw new TagError('unregistered', extlang);
        }
        language = extlang;
    }
    const rest = [tag.extensions, tag.privateUse].filter((part) => part !== undefined).join('-');
    return {
        language: language === 'und' ? undefined : language,
        script: tag.script,
        region: tag.region,
        // Variants are ASCII, so the order of their units of UTF-16 is that of their bytes.
        variants: tag.variants.sort(byUnits),
        rest: rest === '' ? undefined : rest,
    };
}

/**
 * The tag `id` is.
 *
 * @throws {@link TagError} of kind `too_long` where it is longer than the longest tag.
 */
function written(id: Maximal): Tag {
    const subtags = [id.language, id.script, id.region, ...id.variants, id.rest];
    return Tag.parse(subtags.filter((subtag) => subtag !== undefined).join('-'));
}

/**
 * Each subtag a rule may match, in the order of a languageId. One the tag does not have is asked
 * for as nothing, which leaves a key no rule has.
 */
function subtagsOf(id: Id): [Field, string | undefined][] {
    return [
        ['language', id.language],
        ['script', id.script],
        ['region', id.region],
        ...id.variants.map((variant): [Field, string] => ['variant', variant]),
    ];
}

/** `id` with the first rule that matches it applied, or none if none does. */
function replaced(id: Id): Id | undefined {
    const matched = first(id);
    if (matched === undefined) {
        return undefined;
    }
    const [typed, replacement] = matched;
    const has = (field: Field) => typed.some(([named]) => named === field);
    const choices = replacement.split(',') as [string, ...string[]];
    // A region that was split takes the one where the language is most likely spoken, when it is
    // one of them (the Territory Exception), and the first otherwise. A rule of one choice has it.
    const territory = likelyRegion(id);
    const chosen = choices.find((choice) => choice === territory) ?? choices[0];
    const by = partsOf(Tag.parse(chosen));
    const field = (named: Field, source: string | undefined, other: string | undefined) =>
        has(named) ? other : (source ?? other);
    // What the rule matched is taken from the variants, where only a variant can be. Only a rule
    // of variants has variants in its replacement (a test holds that), so the replacement's are
    // added to those left.
    const removed = new Set(typed.map(([, subtag]) => subtag));
    const variants = [...id.variants.filter((variant) => !removed.has(variant)), ...by.variants];
    return {
        language: field('language', id.language, by.language),
        script: field('script', id.script, by.script),
        region: field('region', id.region, by.region),
        variants: [...new Set(variants)].sort(byUnits),
        rest: id.rest,
    };
}

/**
 * The first rule that matches `id`, with the subtags of its type, in the order of UTS #35: a rule
 * with more subtags first, then one with a language, a script, a region, and the variants in
 * alphabetical order.
 *
 * No rule has more than two subtags, which the data's generator holds, so the pairs of the tag's
 * subtags are asked for and then each one alone. Taken in the order of the tag's subtags, that is
 * the order of the rules.
 */
function first(id: Id): [[Field, string | undefined][], string] | undefined {
    const subtags = subtagsOf(id);
    const chosen: [Field, string | undefined][][] = [];
    // Each subtag with every one after it.
    const after = [...subtags];
    for (let one = after.shift(); one !== undefined; one = after.shift()) {
        for (const other of after) {
            chosen.push([one, other]);
        }
    }
    append(
        chosen,
        subtags.map((one) => [one]),
    );
    for (const typed of chosen) {
        const key: (string | undefined)[] = typed[0]?.[0] === 'language' ? [] : ['und'];
        append(
            key,
            typed.map(([, subtag]) => subtag),
        );
        const replacement = rule(lowered(key.join('-')));
        if (replacement !== undefined) {
            return [typed, replacement];
        }
    }
    return undefined;
}

/**
 * The region CLDR finds likely for the language and script of `id`, as a rule writes it, with
 * `und`. A tag with no script is asked for with `undefined`, which CLDR has nothing for.
 */
function likelyRegion(id: Id): string | undefined {
    const language = id.language ?? 'und';
    const found = likely(`${language}-${String(id.script)}`) ?? likely(language);
    return found === undefined ? undefined : `und-${found.region}`;
}
