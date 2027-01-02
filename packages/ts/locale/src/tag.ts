import { byUnits, lower as lowered, upper as raised } from '@nightworksio/lunarlight-shared';

import { type Addressing, addressingOf } from './address.ts';
import { RTL } from './cldr.ts';
import { MOST_BYTES, TagError, textOf, tooLong } from './error.ts';
import { maximize, minimize } from './likely.ts';
import { keyNamed, nameOf } from './names.ts';
import { extendsWith, isGrandfathered, isRegistered, replacement } from './registry.ts';

/**
 * Where each part of a tag starts in its text, which is one past the hyphen of the part before. A
 * tag without a language, for private use or grandfathered, is all `rest`.
 */
interface Starts {
    readonly extlang: number;
    readonly script: number;
    readonly region: number;
    readonly variants: number;
    readonly extensions: number;
    readonly rest: number;
}

const NONE: Starts = { extlang: 0, script: 0, region: 0, variants: 0, extensions: 0, rest: 0 };

/** Which way a text is read, by the name HTML's `dir` and MessageFormat 2's `u:dir` give it. */
export type Direction = 'ltr' | 'rtl';

/**
 * A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
 *
 * It is written in the case the RFC recommends, whatever case it was read in, so two tags that
 * differ in case alone are the same text. Its subtags need not exist: {@link Tag.validate} asks the
 * registry.
 */
export class Tag {
    /** The longest tag that is read, in bytes. The RFC sets no limit, and a tag often comes from a stranger. */
    static readonly MOST_BYTES: number = MOST_BYTES;

    /** The tag, as it is written. */
    readonly text: string;
    readonly #starts: Starts;

    private constructor(text: string, starts: Starts) {
        this.text = text;
        this.#starts = starts;
    }

    /**
     * Reads a tag from bytes, as a header or a file hands it over.
     *
     * @throws {@link TagError} of kind `too_long` for more than 128 bytes, whatever they hold,
     *   `not_utf8` for bytes that are not UTF-8, and otherwise as {@link Tag.parse} refuses the
     *   text.
     */
    static fromBytes(bytes: Uint8Array): Tag {
        return Tag.parse(textOf(bytes));
    }

    /**
     * Reads a tag.
     *
     * @throws {@link TagError} of kind `too_long`, `malformed` or `repeated`.
     */
    static parse(text: string): Tag {
        if (tooLong(text)) {
            throw new TagError('too_long');
        }
        const starts = isGrandfathered(lowered(text)) ? NONE : startsOf(text);
        return new Tag(cased(text), starts);
    }

    /**
     * The primary language: `nl` of `nl-BE`. A tag for private use has none, nor does a
     * grandfathered one, whose parts mean nothing apart.
     */
    get language(): string | undefined {
        return this.#part(0, this.#starts.extlang);
    }

    /** The extended language: `yue` of `zh-yue`. */
    get extlang(): string | undefined {
        return this.#part(this.#starts.extlang, this.#starts.script);
    }

    /** The script: `Hant` of `zh-Hant-TW`. */
    get script(): string | undefined {
        return this.#part(this.#starts.script, this.#starts.region);
    }

    /** The region: `BE` of `nl-BE`, `419` of `es-419`. */
    get region(): string | undefined {
        return this.#part(this.#starts.region, this.#starts.variants);
    }

    /** The variants: `1996` of `de-1996`. */
    get variants(): string[] {
        return this.#part(this.#starts.variants, this.#starts.extensions)?.split('-') ?? [];
    }

    /** The extensions, as they are written: `u-ca-buddhist` of `th-u-ca-buddhist`. */
    get extensions(): string | undefined {
        return this.#part(this.#starts.extensions, this.#starts.rest);
    }

    /** What is for private use, with its `x`: `x-ours` of `en-x-ours`. */
    get privateUse(): string | undefined {
        const rest = this.rest;
        return rest?.startsWith('x') === true ? rest : undefined;
    }

    /** What is for private use, or the whole of a grandfathered tag. */
    get rest(): string | undefined {
        const rest = this.text.slice(this.#starts.rest);
        return rest === '' ? undefined : rest;
    }

    #part(start: number, next: number): string | undefined {
        // A part that is there ends a hyphen before the next one starts.
        return start < next ? this.text.slice(start, next - 1) : undefined;
    }

    /** The tag, as it is written. */
    toString(): string {
        return this.text;
    }

    /**
     * The tag with the script and region it leaves out, and its language if it is `und`, as CLDR
     * finds them likely: `en` is `en-Latn-US`, `zh-TW` is `zh-Hant-TW`, and `und-Cyrl` is
     * `ru-Cyrl-RU`.
     *
     * This is Add Likely Subtags of UTS #35. The tag is first made canonical as CLDR's aliases
     * say, which is more than {@link Tag.canonical} does: `iw` is `he` and `sh` is `sr-Latn`, and
     * the script `Zzzz` and the region `ZZ`, which say nothing, are left out. A subtag the tag has
     * is never changed, so `en-Cyrl` is `en-Cyrl-US`. The variants are put in alphabetical order,
     * and what follows them is kept as it is written.
     *
     * @throws {@link TagError} of kind `no_likely_subtags` for a language CLDR knows nothing of,
     *   unless the tag has its script and region already, `unregistered` for an extended language
     *   that is not one of the tag's language, and `too_long` where the tag would be too long.
     */
    maximize(): Tag {
        return maximize(this);
    }

    /**
     * The shortest tag that {@link Tag.maximize} gives the same tag for: `en-Latn-US` is `en`,
     * `zh-Hant-TW` is `zh-TW`, and `zh-Hans-CN` is `zh`.
     *
     * This is Remove Likely Subtags of UTS #35, which keeps the region rather than the script where
     * either would do, as CLDR does by default: `zh-Hant` is `zh-TW`. The variants and what follows
     * them are kept as `maximize` keeps them.
     *
     * @throws {@link TagError} as {@link Tag.maximize}.
     */
    minimize(): Tag {
        return minimize(this);
    }

    /**
     * What CLDR calls the language in English: `Dutch` for `nl`, `Flemish` for `nl-BE`, and
     * `Traditional Chinese` for `zh-Hant-TW`.
     *
     * The tag is first made canonical, so `iw` is named as `he` is. Its name is CLDR's for the
     * first of its language with its script and region, with its region, with its script, and
     * alone, that CLDR names, as UTS #35 finds a locale's display name. A region CLDR does not name
     * the language with is left unsaid: no name of a region is carried. A tag without a language,
     * as `x-ours`, has no name.
     */
    englishName(): string | undefined {
        return nameOf('english', this.canonical());
    }

    /**
     * What CLDR calls the language in that language: `Nederlands` for `nl`, and `français` for
     * `fr`, in lower case as CLDR writes it. It is found as {@link Tag.englishName} is, and a
     * language CLDR has no locale of, as `tl`, has none.
     */
    ownName(): string | undefined {
        return nameOf('own', this.canonical());
    }

    /**
     * The language `name` is the English or the own name of, as CLDR names it: `nl` for `Dutch`
     * and for `Nederlands`, `pt-BR` for `Brazilian Portuguese`.
     *
     * A name is matched without its case and its accents, so `NORSK BOKMAL` is `nb`, through the
     * folding table every implementation reads, and the name must be the whole of `name`: the
     * spaces around it are the caller's to take away.
     */
    static named(name: string): Tag | undefined {
        const key = keyNamed(name);
        return key === undefined ? undefined : Tag.parse(key);
    }

    /**
     * Which way the language is written: as its script is, which is the tag's own or the one
     * {@link Tag.maximize} finds likely. `ar` and `pa-PK` are written from right to left, as are
     * `ar-Arab` and `und-IL`, and `pa`, `ar-Latn` and `en` from left to right.
     *
     * CLDR's script metadata says which scripts are written from right to left. A tag whose script
     * cannot be told, as `x-ours` and a language CLDR knows nothing of, is written from left to
     * right, since an answer is needed and that is what a page assumes without one.
     */
    direction(): Direction {
        const script = likelyScript(this) ?? this.script;
        return script !== undefined && RTL.includes(script) ? 'rtl' : 'ltr';
    }

    /**
     * What is known of how the language addresses its reader: the words that do so formally and
     * informally, as German `Sie` and `du`, that it has one way only, or nothing.
     *
     * The tag is first made {@link Tag.canonical}, so `mo` is answered as `ro` is. The words are
     * its language's, and where the data has words for its region, those as well: in Portugal
     * `você` keeps a reader at a distance, and in Brazil it is how everyone is addressed and tells
     * nothing, so `pt-PT` has it and `pt` and `pt-BR` do not. A tag without a region is not given
     * the likely one.
     *
     * The words are in the script the language is likely written in, so a tag that names another
     * script, as `ru-Latn`, is unknown. Variants and extensions change nothing.
     */
    addressing(): Addressing {
        const tag = this.canonical();
        return addressingOf(tag.language, tag.script, tag.region);
    }

    /**
     * The tag read by the grammar alone, even where it is grandfathered: UTS #35 reads
     * `art-lojban` as a language and a variant. A grandfathered tag the grammar cannot read, such
     * as `i-klingon`, is refused.
     *
     * @internal
     */
    regular(): Tag {
        return new Tag(this.text, startsOf(this.text));
    }

    /**
     * The one form of the tags that mean the same (RFC 5646, 4.5): each deprecated subtag replaced
     * by its successor, an extended language alone, and the extensions in order. `iw` is `he`,
     * `zh-yue` is `yue`, and `en-BU` is `en-MM`. Making a canonical tag canonical changes
     * nothing, and a tag stays as it is where its canonical form would be too long.
     */
    canonical(): Tag {
        const text = replaced(this);
        try {
            return Tag.parse(replacement('tag', text) ?? text);
        } catch {
            return this;
        }
    }

    /**
     * Asks the IANA registry whether each subtag exists, as RFC 5646 (2.2.9) calls a tag valid. A
     * deprecated subtag exists. What an extension holds is its own, and what is for private use is
     * nobody else's, so neither is looked at.
     *
     * @throws {@link TagError} of kind `unregistered`, with the first subtag that does not exist.
     */
    validate(): void {
        const asked: [string, string | undefined][] = [
            ['language', this.language],
            ['script', this.script],
            ['region', this.region],
            ...this.variants.map((variant): [string, string] => ['variant', variant]),
        ];
        const unknown = asked.find(
            ([kind, subtag]) => subtag !== undefined && !isRegistered(kind, lowered(subtag)),
        );
        const subtag = unknown?.[1] ?? this.#strayExtlang();
        if (subtag !== undefined) {
            throw new TagError('unregistered', subtag);
        }
    }

    /** The extended language, when it is not one of this tag's language. */
    #strayExtlang(): string | undefined {
        const { extlang, language } = this;
        return extlang !== undefined && !(language !== undefined && extendsWith(language, extlang))
            ? extlang
            : undefined;
    }
}

/** Reads the subtags of a text from its first to its last. */
class Reader {
    at = 0;
    readonly #text: string;

    constructor(text: string) {
        this.#text = text;
    }

    /** The next subtag, when it is `wanted` there. */
    take(wanted: (subtag: string) => boolean): string | undefined {
        const subtag = this.next();
        if (subtag === undefined || !wanted(subtag)) {
            return undefined;
        }
        this.at += subtag.length + 1;
        return subtag;
    }

    /**
     * Subtags of `shortest` to 8 characters for as long as there are any: what an extension's
     * letter, or the `x` of private use, must have after it.
     */
    contents(of: string, shortest: number): void {
        const content = (subtag: string) =>
            alphanumeric(subtag) && subtag.length >= shortest && subtag.length <= 8;
        if (this.take(content) === undefined) {
            throw new TagError('malformed', of);
        }
        while (this.take(content) !== undefined);
    }

    next(): string | undefined {
        return this.at > this.#text.length ? undefined : this.#text.slice(this.at).split('-')[0];
    }
}

/** Where each part of `text` starts, by the grammar of RFC 5646 (2.1). */
function startsOf(text: string): Starts {
    const reader = new Reader(text);
    let starts = NONE;
    const language = reader.take((subtag) => letters(subtag) && subtag.length >= 2);
    if (language !== undefined) {
        const extlang = reader.at;
        if (language.length <= 3) {
            for (let more = 0; more < 3; more++) {
                reader.take((subtag) => letters(subtag) && subtag.length === 3);
            }
        }
        const script = reader.at;
        reader.take((subtag) => letters(subtag) && subtag.length === 4);
        const region = reader.at;
        reader.take(isRegion);
        const variants = reader.at;
        const seen = new Set<string>();
        let subtag: string | undefined;
        while ((subtag = reader.take(isVariant)) !== undefined) {
            once(seen, subtag);
        }
        const extensions = reader.at;
        while ((subtag = reader.take((one) => singleton(one) && !isPrivate(one))) !== undefined) {
            once(seen, subtag);
            reader.contents(subtag, 2);
        }
        starts = { extlang, script, region, variants, extensions, rest: reader.at };
    }
    const opened = reader.take(isPrivate);
    if (opened !== undefined) {
        reader.contents(opened, 1);
    }
    const left = reader.next();
    if (left !== undefined) {
        throw new TagError('malformed', left);
    }
    return starts;
}

/** Refuses a second `subtag`: which of the two is meant cannot be told. */
function once(seen: Set<string>, subtag: string): void {
    const lower = lowered(subtag);
    if (seen.has(lower)) {
        throw new TagError('repeated', lower);
    }
    seen.add(lower);
}

/** The script `tag` is likely written in, where CLDR knows one. */
function likelyScript(tag: Tag): string | undefined {
    try {
        return maximize(tag).script;
    } catch {
        return undefined;
    }
}

/** Whether `subtag` is ASCII letters and digits alone. */
export function alphanumeric(subtag: string): boolean {
    return /^[A-Za-z0-9]*$/.test(subtag);
}

/** Letters alone, and not more than any subtag has. */
export function letters(subtag: string): boolean {
    return /^[A-Za-z]{0,8}$/.test(subtag);
}

/** Whether `subtag` is a region: two letters, or three digits. */
export function isRegion(subtag: string): boolean {
    return /^(?:[A-Za-z]{2}|\d{3})$/.test(subtag);
}

/** Whether `subtag` is a variant: five to eight letters and digits, or four that open with a digit. */
export function isVariant(subtag: string): boolean {
    return /^(?:\d[A-Za-z0-9]{3}|[A-Za-z0-9]{5,8})$/.test(subtag);
}

function isPrivate(subtag: string): boolean {
    return subtag === 'x' || subtag === 'X';
}

/**
 * Whether `subtag` is the letter or digit that opens an extension or what is for private use.
 */
export function singleton(subtag: string): boolean {
    return subtag.length === 1 && alphanumeric(subtag);
}

/**
 * How many letters of `subtag` RFC 5646 writes as capitals, where it is `placed` after the
 * language and before any extension: a region's two, and a script's first.
 */
function capitalsOf(subtag: string, placed: boolean): number {
    if (!placed) {
        return 0;
    }
    if (subtag.length === 2) {
        return 2;
    }
    return subtag.length === 4 ? 1 : 0;
}

/**
 * `text` in the case RFC 5646 (2.1.1) recommends: a script as `Latn`, a region as `NL`, and the
 * rest in lower case. What follows the letter of an extension is in lower case whatever it is.
 */
export function cased(text: string): string {
    let opened = false;
    return text
        .split('-')
        .map((subtag, at) => {
            opened ||= singleton(subtag);
            const capitals = capitalsOf(subtag, at > 0 && !opened);
            return raised(subtag.slice(0, capitals)) + lowered(subtag.slice(capitals));
        })
        .join('-');
}

/**
 * The tag in lower case, with each of its parts replaced. The whole is looked up after its parts,
 * because a replaced part may leave a tag that is deprecated as a whole.
 */
function replaced(tag: Tag): string {
    const lower = (part: string | undefined) => (part === undefined ? undefined : lowered(part));
    let [language, extlang] = [lower(tag.language), lower(tag.extlang)];
    if (language !== undefined && extlang !== undefined && extendsWith(language, extlang)) {
        [language, extlang] = [extlang, undefined];
    }
    const variants: string[] = [];
    for (const variant of tag.variants) {
        const now = current('variant', lowered(variant));
        if (!variants.includes(now)) {
            variants.push(now);
        }
    }
    const region = lower(tag.region);
    return [
        language === undefined ? undefined : current('language', language),
        extlang,
        lower(tag.script),
        region === undefined ? undefined : current('region', region),
        ...variants,
        ...sorted(tag.extensions),
        lower(tag.rest),
    ]
        .filter((subtag) => subtag !== undefined)
        .join('-');
}

/** What `subtag` is called now. */
function current(kind: 'language' | 'region' | 'variant', subtag: string): string {
    return replacement(kind, subtag) ?? subtag;
}

/** Each extension with its contents, in the order of their letters. */
function sorted(extensions: string | undefined): string[] {
    const all: string[] = [];
    // The first subtag is a singleton, so every other one comes after one.
    for (const subtag of extensions?.split('-') ?? []) {
        all.push(subtag.length > 1 ? `${String(all.pop())}-${subtag}` : subtag);
    }
    // Subtags are ASCII, so the order of their units of UTF-16 is that of their bytes.
    return all.sort(byUnits);
}
