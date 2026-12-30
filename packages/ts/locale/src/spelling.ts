import { lower as lowered } from '@nightworksio/lunarlight-shared';

import { TagError, textOf, tooLong } from './error.ts';
import { Tag, alphanumeric, isRegion, isVariant, letters } from './tag.ts';

/** The name of a {@link Spelling}: the one it has in every language. */
export type System = 'posix' | 'android' | 'underscored' | 'bcp47';

/**
 * The scripts a POSIX locale names in its `@modifier`, as in `sr@latin`, with the subtag of each.
 */
const SCRIPTS: readonly (readonly [string, string])[] = [
    ['Latn', 'latin'],
    ['Cyrl', 'cyrillic'],
    ['Deva', 'devanagari'],
    ['Arab', 'arabic'],
];

/**
 * A system that writes a language its own way: `pt_BR` for the language tag `pt-BR` in a POSIX
 * locale, and `pt-rBR` in an Android resource.
 *
 * {@link Spelling.read} takes a text in the system's spelling and gives the tag it means, and
 * {@link Spelling.write} gives the text back. Writing a tag and reading the text gives the same
 * tag. Reading a text and writing its tag gives the same text, up to case, which means nothing in a
 * tag either, except where a system has a second form of one language: each says which, and reads
 * it, and writes the first.
 *
 * A tag holds parts a system has no place for, and a system has parts no tag holds. Either is
 * refused with a {@link TagError} of kind `unspellable`, rather than left out or read as something
 * near it: a translation found under a name that means another language is worse than none.
 *
 * ```ts
 * Spelling.POSIX.read('sr_RS@latin').text; // 'sr-Latn-RS'
 * Spelling.ANDROID.write(Tag.parse('sr-Latn-RS')); // 'b+sr+Latn+RS'
 * Spelling.UNDERSCORED.write(Tag.parse('zh-Hant-TW')); // 'zh_Hant_TW'
 * const [tag, spelling] = Spelling.readAny('pt-rBR'); // pt-BR, Spelling.ANDROID
 * ```
 */
export class Spelling {
    /**
     * A POSIX locale name, as `LANG`, `setlocale` and gettext's catalogs have it:
     * `language[_territory][.codeset][@modifier]`, such as `pt_BR` and `sr_RS@latin`.
     *
     * The language has two or three letters, and the territory is a region. The modifier is a
     * script where it names one (`latin` is `Latn`, `cyrillic` is `Cyrl`, `devanagari` is `Deva`,
     * `arabic` is `Arab`) and otherwise a variant, as in `ca_ES@valencia`. A modifier that is
     * neither, such as the currency of `de_DE@euro`, is refused, and so are `C` and `POSIX`, which
     * name no language. A tag with a script the list does not name, with both a script and a
     * variant, or with more than one variant, has no POSIX name: {@link Spelling.UNDERSCORED}
     * spells every tag.
     *
     * A codeset names how the text is encoded, which is no part of a language. UTF-8 is read,
     * however it is written (`UTF-8`, `utf8`), and never written: it is what every text here is
     * already, so nothing is lost. Any other codeset is refused, because it says the caller's bytes
     * are not UTF-8, and a bare language would hide that.
     */
    static readonly POSIX: Spelling = new Spelling('posix');
    /**
     * An Android resource qualifier for a language: `pt` and `pt-rBR`, or the BCP 47 form with `+`
     * between its subtags, `b+sr+Latn` and `b+es+419`. It is the qualifier alone, without `values-`
     * or the qualifiers around it.
     *
     * Android holds a language of two or three letters, a script, a region and one variant. A tag
     * is written in the first form when it can be, because older devices read only that one, and
     * the BCP 47 form of such a tag, `b+pt+BR`, is read as well. The language `car` is always
     * written in the second form, because Android reads `car` alone as the car dock.
     */
    static readonly ANDROID: Spelling = new Spelling('android');
    /**
     * The tag with `_` between its subtags, such as `zh_Hant_TW`, as many translation frameworks
     * name their files. It spells every tag.
     */
    static readonly UNDERSCORED: Spelling = new Spelling('underscored');
    /**
     * The tag itself, as BCP 47 writes it, with `-` between its subtags: `pt-BR`, `zh-Hant-TW`. It
     * spells every tag, and is here so that {@link Spelling.readAny} can say a name was written so.
     */
    static readonly BCP47: Spelling = new Spelling('bcp47');

    /** Which system this is. */
    readonly system: System;

    private constructor(system: System) {
        this.system = system;
    }

    /** The system `name` names, as {@link Spelling.system} gives it, or `undefined`. */
    static named(name: string): Spelling | undefined {
        return EVERY.find((spelling) => spelling.system === name);
    }

    /**
     * The language `text` spells, in whichever of these systems wrote it, and that system: for a
     * name found where any of them may have written it, such as a file of a catalog, read once
     * rather than tried in each system in turn.
     *
     * The system is told by the marks only it makes, so a name is read by one system alone and its
     * refusal is that system's:
     *
     * - a `@` or a `.`, and the names `C` and `POSIX`, are POSIX's: `sr_RS@latin`, `pt_BR.UTF-8`,
     *   and `C`, which is refused;
     * - a `b+` that opens it, and a region after an `r`, written in upper case as Android's files
     *   write it, are Android's: `b+sr+Latn` and `pt-rBR`. A region in lower case is not told so,
     *   because BCP 47 reads `sgn-rsl` as a language with an extended one;
     * - a `_` is POSIX's where POSIX reads the name, as it does `pt_BR`, and otherwise the
     *   underscored tag's, as `zh_Hant_TW` is. Of two systems that write a name alike, the one that
     *   writes fewer tags is told, as it says more of where the name came from;
     * - anything else is {@link Spelling.BCP47}'s: `pt-BR`, and a language alone, such as `pt`,
     *   which every system writes alike.
     *
     * The system told writes the tag back as {@link Spelling.read} says, so a caller writes another
     * language as its other names are written. A name that every system writes alike says little
     * of that, and a caller that has several names finds the systems each of them is read by with
     * {@link Spelling.read}.
     *
     * @throws {@link TagError} of kind `too_long` for a text longer than 128 bytes, and otherwise as
     *   the system told refuses it in {@link Spelling.read}, the underscored tag's where neither
     *   POSIX nor it reads a name with a `_`.
     */
    static readAny(text: string): [Tag, Spelling] {
        // Each system refuses a text that is too long, and so the one it is told to be does.
        let spelling = Spelling.BCP47;
        if (/[@.]/u.test(text) || text === 'C' || text === 'POSIX') {
            spelling = Spelling.POSIX;
        } else if (lowered(text.slice(0, 2)) === 'b+' || androidRegion(text)) {
            spelling = Spelling.ANDROID;
        } else if (text.includes('_')) {
            try {
                return [Spelling.POSIX.read(text), Spelling.POSIX];
            } catch {
                spelling = Spelling.UNDERSCORED;
            }
        }
        return [spelling.read(text), spelling];
    }

    /**
     * The language `bytes` spell, and the system that wrote them, as {@link Spelling.readAny} tells
     * it, as a file name hands them over.
     *
     * @throws {@link TagError} of kind `too_long` for more than 128 bytes, whatever they hold,
     *   `not_utf8` for bytes that are not UTF-8, and otherwise as {@link Spelling.readAny} refuses
     *   the text.
     */
    static readAnyBytes(bytes: Uint8Array): [Tag, Spelling] {
        return Spelling.readAny(textOf(bytes));
    }

    /**
     * The language `bytes` spell in this system, as an environment variable or a file name hands
     * them over.
     *
     * @throws {@link TagError} of kind `too_long` for more than 128 bytes, whatever they hold,
     *   `not_utf8` for bytes that are not UTF-8, and otherwise as {@link Spelling.read} refuses the
     *   text.
     */
    readBytes(bytes: Uint8Array): Tag {
        return this.read(textOf(bytes));
    }

    /**
     * The language `text` spells in this system. The language need not exist:
     * {@link Tag.validate} asks the registry.
     *
     * @throws {@link TagError} of kind `too_long` for a text longer than 128 bytes, `malformed` for
     *   one that is not spelled as this system spells a language, and `unspellable` for one with a
     *   part no tag holds, or that means a tag this system cannot write back.
     */
    read(text: string): Tag {
        if (tooLong(text)) {
            throw new TagError('too_long');
        }
        const tag = Tag.parse(hyphensOf(this.system, text));
        // A text that reads as a tag this system cannot write would not come back: `zh@hakka`
        // reads as the grandfathered `zh-hakka`, whose parts mean nothing apart.
        this.write(tag);
        return tag;
    }

    /**
     * `tag` as this system spells it.
     *
     * @throws {@link TagError} of kind `unspellable`, with the first part of the tag this system
     *   has no place for.
     */
    write(tag: Tag): string {
        if (this.system === 'posix') {
            return writePosix(tag);
        }
        if (this.system === 'android') {
            return writeAndroid(tag);
        }
        if (this.system === 'bcp47') {
            return tag.text;
        }
        return tag.text.replaceAll('-', '_');
    }

    /** The name of the system. */
    toString(): string {
        return this.system;
    }
}

/** `text`, spelled as `system` spells a language, as a tag spells it, with hyphens. */
function hyphensOf(system: System, text: string): string {
    if (system === 'posix') {
        return posix(text);
    }
    if (system === 'android') {
        return android(text);
    }
    if (system === 'bcp47') {
        return text;
    }
    return hyphenated(text, '_');
}

/** Every system, in the order {@link Spelling.named} looks for a name. */
const EVERY: readonly Spelling[] = [
    Spelling.POSIX,
    Spelling.ANDROID,
    Spelling.UNDERSCORED,
    Spelling.BCP47,
];

/**
 * Whether `text` holds Android's mark of a region as its second subtag: an `r` and two more
 * ASCII characters, the first a letter in upper case, as in `pt-rBR`. Android reads the `r` in either
 * case, and so does this. An extended language that starts with an `r` is written in lower case, as
 * `sgn-rsl`, and is not told so; what follows the `r` is Android's to refuse.
 */
function androidRegion(text: string): boolean {
    // A text with no second subtag asks of `undefined`, which is no region.
    return /^[rR][A-Z][\0-\x7F]$/u.test(String(text.split('-')[1]));
}

/** `text` cut at the first `separator`, or whole with nothing after it. */
function cut(text: string, separator: string): [string, string | undefined] {
    const at = text.indexOf(separator);
    return at < 0 ? [text, undefined] : [text.slice(0, at), text.slice(at + separator.length)];
}

/** The tag a POSIX locale name spells, with hyphens. */
function posix(text: string): string {
    const [named, modifier] = cut(text, '@');
    const [name, codeset] = cut(named, '.');
    if (name === 'C' || name === 'POSIX') {
        throw unspellable(name);
    }
    const [language, territory] = cut(name, '_');
    if (!short(language)) {
        throw malformed(language);
    }
    if (territory !== undefined && !isRegion(territory)) {
        throw malformed(territory);
    }
    if (codeset === '') {
        throw malformed('');
    }
    if (codeset !== undefined && !utf8(codeset)) {
        throw unspellable(codeset);
    }
    const [script, variant]: Modified =
        modifier === undefined ? [undefined, undefined] : modifierOf(modifier);
    return [language, script, territory, variant]
        .filter((subtag) => subtag !== undefined)
        .join('-');
}

/**
 * What gettext's modifier names: a script, which follows the language, or a variant, which follows
 * the rest.
 */
/** The script and the variant a POSIX modifier names. */
type Modified = [script: string | undefined, variant: string | undefined];

function modifierOf(modifier: string): Modified {
    const script = SCRIPTS.find(([, named]) => named === lowered(modifier));
    if (script !== undefined) {
        return [script[0], undefined];
    }
    if (isVariant(modifier)) {
        return [undefined, modifier];
    }
    if (alphanumeric(modifier) && modifier !== '') {
        throw unspellable(modifier);
    }
    throw malformed(modifier);
}

/**
 * Whether `codeset` names UTF-8, in any of the ways locales write it. As the C library does, only
 * its ASCII letters and digits are compared, in lower case.
 */
function utf8(codeset: string): boolean {
    return lowered(codeset.replace(/[^A-Za-z0-9]/gu, '')) === 'utf8';
}

function writePosix(tag: Tag): string {
    const [language, variant] = plain(tag);
    const script = tag.script;
    let modifier = '';
    if (script !== undefined) {
        if (variant !== undefined) {
            throw unspellable(variant);
        }
        const named = SCRIPTS.find(([subtag]) => subtag === script);
        if (named === undefined) {
            throw unspellable(script);
        }
        modifier = named[1];
    } else if (variant !== undefined) {
        // `sr@latin` is read as a script, so a variant of that name would not come back.
        if (SCRIPTS.some(([, named]) => named === variant)) {
            throw unspellable(variant);
        }
        modifier = variant;
    }
    const region = tag.region === undefined ? '' : `_${tag.region}`;
    const modified = modifier === '' ? '' : `@${modifier}`;
    return `${language}${region}${modified}`;
}

/** The tag an Android qualifier spells, with hyphens. */
function android(text: string): string {
    if (text.startsWith('b+') || text.startsWith('B+')) {
        return hyphenated(text.slice(2), '+');
    }
    const [language, qualifier] = cut(text, '-');
    if (!short(language) || lowered(language) === 'car') {
        throw malformed(language);
    }
    if (qualifier === undefined) {
        return language;
    }
    // Android's `r` tells a region from a language. Android reads every qualifier in lower case,
    // so `R` is the same letter.
    const region = qualifier.slice(1);
    if (!/^[rR]/u.test(qualifier) || region.length !== 2 || !letters(region)) {
        throw malformed(qualifier);
    }
    return `${language}-${region}`;
}

function writeAndroid(tag: Tag): string {
    const [language, variant] = plain(tag);
    const region = tag.region;
    // Android reads `car` alone as the car dock, and its first form holds a language and a region
    // of two letters and nothing more.
    if (language !== 'car' && tag.script === undefined && variant === undefined) {
        if (region === undefined) {
            return language;
        }
        if (region.length === 2) {
            return `${language}-r${region}`;
        }
    }
    return `b+${tag.text.replaceAll('-', '+')}`;
}

/**
 * The language of a tag that has no more than a language of two or three letters, a script, a
 * region and one variant, and its variant: what POSIX and Android have places for.
 */
function plain(tag: Tag): [string, string | undefined] {
    const language = tag.language;
    if (language === undefined) {
        throw unspellable(tag.text);
    }
    if (language.length > 3) {
        throw unspellable(language);
    }
    const [variant, second] = tag.variants;
    const unheld = tag.extlang ?? second ?? tag.extensions ?? tag.privateUse;
    if (unheld !== undefined) {
        throw unspellable(unheld);
    }
    return [language, variant];
}

/**
 * Whether `language` is of two or three letters, as ISO 639 has them and POSIX and Android read
 * them. One that is not letters is refused here, before any other part of the name is looked at, as
 * the crate refuses it.
 */
function short(language: string): boolean {
    return letters(language) && language.length >= 2 && language.length <= 3;
}

/**
 * `text` with hyphens for the `separator` between its subtags. A hyphen in it is refused, because
 * this system separates something else with it.
 */
function hyphenated(text: string, separator: string): string {
    const subtags = text.split(separator);
    const hyphened = subtags.find((subtag) => subtag.includes('-'));
    if (hyphened !== undefined) {
        throw malformed(hyphened);
    }
    return subtags.join('-');
}

function malformed(subtag: string): TagError {
    return new TagError('malformed', subtag);
}

function unspellable(part: string): TagError {
    return new TagError('unspellable', part);
}
