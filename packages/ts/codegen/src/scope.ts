// The names of one scope, each of its own, as the Rust crate's `Scope` takes them.

import { lower } from '@nightworksio/lunarlight-bytes';

import { between, cased, type Casing } from './casing.ts';
import { MARKS } from './data.ts';
import type { Language } from './escape.ts';
import { isReserved, type Place, spelled } from './reserved.ts';

/** How a {@link Scope} is asked to compare, keep and bound its names. */
export interface ScopeOptions {
    /**
     * Whether two names that differ in the case of ASCII alone are one, also where the language
     * tells them apart: for PHP's methods, and for names that files are named after, on a disk that
     * folds case.
     */
    readonly folded?: boolean;
    /**
     * Names kept for the caller beside the words the language keeps: what the generated code names
     * for itself, or the names of a scope around this one that none here may hide.
     */
    readonly keeping?: readonly string[];
    /** How many names the scope holds at most, {@link Scope.NAMES} where it is left out. */
    readonly names?: number;
    /** How many bytes a name is at most, {@link Scope.LENGTH} where it is left out. */
    readonly length?: number;
}

/** A name a {@link Scope} took, and what it yielded to where {@link Scope.numbered} numbered it. */
export interface Named {
    /** The name that was taken. */
    readonly name: string;
    /** The name it would have had, where another source had it, so that this one has a number. */
    readonly wanted: string | undefined;
    /** The source that has the name this one wanted. */
    readonly first: string | undefined;
}

/**
 * Why a {@link Scope} takes no name for a `source`, by its kind:
 *
 * - `empty`: the source gives a name of nothing, as a text without a word is cased.
 * - `taken`: two sources give one name: the `first`, which has it, and the `source`, which has
 *   none.
 * - `reserved`: the name is a word the language keeps from the scope's place, or one the caller
 *   keeps.
 * - `malformed`: the name is none in every language: it holds a character that is no ASCII letter,
 *   digit or `_`, it starts with a digit and is not to be respelled, or it is in kebab case. Or it
 *   is a text that was reported and holds a character beyond ASCII that a name would leave out,
 *   the first of which is `held`.
 * - `long`: the name, as it would be written, is longer than the `most` bytes a name may be.
 * - `full`: the scope holds the `most` names it may.
 */
export type Refusal =
    | { readonly kind: 'empty'; readonly source: string }
    | {
          readonly kind: 'taken';
          readonly name: string;
          readonly first: string;
          readonly source: string;
      }
    | { readonly kind: 'reserved'; readonly name: string; readonly source: string }
    | {
          readonly kind: 'malformed';
          readonly name: string;
          readonly source: string;
          readonly held?: string;
      }
    | {
          readonly kind: 'long';
          readonly name: string;
          readonly source: string;
          readonly most: number;
      }
    | { readonly kind: 'full'; readonly source: string; readonly most: number };

/** Thrown by a {@link Scope} that takes no name for a source, with why as its {@link Refusal}. */
export class Unnamed extends Error {
    /** The kind of its refusal, the same in every language. */
    readonly kind: Refusal['kind'];
    /** Why no name was taken, and for which source. */
    readonly refusal: Refusal;

    constructor(refusal: Refusal) {
        super(said(refusal));
        this.name = 'Unnamed';
        this.kind = refusal.kind;
        this.refusal = refusal;
    }
}

/** What `refusal` says, as the Rust crate says it. A long name is as long as its fault. */
function said(refusal: Refusal): string {
    switch (refusal.kind) {
        case 'empty':
            return `\`${refusal.source}\` gives no name`;
        case 'taken':
            return `\`${refusal.name}\` names both \`${refusal.first}\` and \`${refusal.source}\``;
        case 'reserved':
            return `\`${refusal.name}\`, which names \`${refusal.source}\`, is a word that is kept`;
        case 'malformed':
            return `\`${refusal.name}\`, which names \`${refusal.source}\`, ${wrong(refusal.held)}`;
        case 'long':
            return `the name of \`${refusal.source}\` is longer than ${String(refusal.most)} bytes`;
        case 'full':
            return `\`${refusal.source}\` is one name more than the ${String(refusal.most)} a scope holds`;
    }
}

/** What is wrong with a malformed name: what it holds that no name can, where that is it. */
function wrong(held: string | undefined): string {
    if (held === undefined) {
        return 'is no name';
    }
    // A mark shows on the character before it, so the code point is said too.
    const point = Number(held.codePointAt(0)).toString(16).toUpperCase().padStart(4, '0');
    return `holds \`${held}\` (U+${point}), which no name can hold`;
}

/**
 * What finds a character beyond ASCII that a name would lose the meaning of: a letter of any
 * script, a number or a combining mark. It reads by code point, so a letter beyond the first plane
 * is one character. The marks are the crate's table, and the letters and numbers the engine's.
 * `lost` makes it the first time it is asked.
 */
const READ: { held?: RegExp } = {};

/** What opens the escape of a code point in a pattern, before its hexadecimal digits. */
const ESCAPE = String.raw`\u{`;

/**
 * The combining marks of the table as the ranges of a character class: the run `300-36f` is
 * `\u{300}-\u{36f}`, and `9bc` alone `\u{9bc}`. The table's second line holds them, after its
 * name.
 */
function marks(): string {
    const line = String(MARKS.split('\n')[1]);
    const runs = line.slice(line.indexOf(' ') + 1);
    const next = `}${ESCAPE}`;
    const through = `}-${ESCAPE}`;
    return `${ESCAPE}${runs.replaceAll(' ', next).replaceAll('-', through)}}`;
}

/**
 * The first character of `text` that a name of ASCII would lose the meaning of.
 *
 * A word ends at every character that is no ASCII letter or digit, which is what a full stop, a
 * dash or a no-break space is for, in ASCII or beyond it. A letter is another matter: `café` would
 * be named `caf`, `e` with U+0301 after it `cafe`, and a name in Cyrillic alone would be nothing.
 */
function lost(text: string): string | undefined {
    READ.held ??= new RegExp(String.raw`(?!\p{ASCII})[\p{Alphabetic}\p{N}${marks()}]`, 'u');
    return READ.held.exec(text)?.[0];
}

/** A name as it is found free, with the name wanted and the source that has it where it yielded. */
export interface Found {
    readonly name: string;
    readonly yielded: readonly [wanted: string, first: string] | undefined;
}

/**
 * The names taken in one scope and the first free one a name gives, within no bound and whatever a
 * name holds: what a {@link Scope} checks before it asks, and what a generator names its own
 * things by, made of the words of a schema that its reader bounds.
 */
export class Roll {
    readonly #language: Language;
    readonly #place: Place;
    readonly #folds: boolean;
    readonly #kept: readonly string[] | undefined;
    /** Each name taken, as the scope compares one, and the source that took it. */
    readonly #sources = new Map<string, string>();

    /**
     * No name of `place` in `language` yet, two that differ in the case of ASCII alone one name
     * where `folded` or where the language reads them so, and each of `keeping` the caller's.
     */
    constructor(
        language: Language,
        place: Place,
        folded: boolean,
        keeping: readonly string[] | undefined,
    ) {
        this.#language = language;
        this.#place = place;
        this.#folds = folded || (language === 'php' && (place === 'type' || place === 'function'));
        this.#kept = keeping?.map((name) => this.key(name));
    }

    /** The language the names are of. */
    get language(): Language {
        return this.#language;
    }

    /** The place the names stand in. */
    get place(): Place {
        return this.#place;
    }

    /** Whether two names that differ in the case of ASCII alone are one. */
    get folds(): boolean {
        return this.#folds;
    }

    /** How many names are taken. */
    get size(): number {
        return this.#sources.size;
    }

    /** `name` as it is compared: in lower case where case is folded. */
    key(name: string): string {
        return this.#folds ? lower(name) : name;
    }

    /** Whether the caller keeps the name `key` is. */
    keeps(key: string): boolean {
        return this.#kept?.includes(key) === true;
    }

    /** The source that has the name `key` is. */
    source(key: string): string | undefined {
        return this.#sources.get(key);
    }

    /** Keeps `name` for `source`. */
    keep(name: string, source: string): void {
        this.#sources.set(this.key(name), source);
    }

    /**
     * The name `name` gives, free: as it is written, or with the first number from 2 that frees
     * it, a word after it as `casing` joins one. Each number makes a name of its own, so
     * among the name and as many numbers as there are names taken, one is free: the numbers tried
     * are bounded by the names held, whatever they are.
     */
    free(name: string, casing: Casing): Found {
        const first = this.#spelled(name);
        const before = this.source(this.key(first));
        let free = first;
        for (let number = 2; number <= this.#sources.size + 1; number += 1) {
            if (!this.#sources.has(this.key(free))) {
                break;
            }
            const digits = String(number);
            free = this.#spelled(name + between(casing, name, digits) + digits);
        }
        return { name: free, yielded: before === undefined ? undefined : [first, before] };
    }

    /** Takes the name `name` gives for `source`, with a number where it is taken. */
    take(name: string, casing: Casing, source: string): Found {
        const found = this.free(name, casing);
        this.keep(found.name, source);
        return found;
    }

    /** `name` as the language writes it in the place, clear of the names kept by a `_` after it. */
    #spelled(name: string): string {
        const own = spelled(this.#language, name, this.#place);
        return this.keeps(this.key(own)) ? `${own}_` : own;
    }
}

/**
 * The names of one scope of generated code: the constants of a class, the fields of a struct, the
 * types of a module. No two of them are one name.
 *
 * A generator names things after a stranger's texts and hands each here with what it came from,
 * its source. A call either numbers a name that is taken ({@link Scope.numbered}) or throws what
 * is wrong with it and takes nothing ({@link Scope.reported}).
 *
 * The two are handed different things. `numbered` is handed a name, cased by its caller, and
 * respells it where the language has to. `reported` is handed the text and cases it itself, so
 * that a text that gives no name is a fault it names like the others, and it respells nothing.
 *
 * - A scope is of the names of one {@link Place} in one {@link Language}, which decide the words no
 *   name may be.
 * - Two names differ where the language tells them apart: by every code unit, but in PHP's types
 *   and functions, which PHP reads in any case of ASCII, so `Pet` and `PET` are one. A scope that
 *   is `folded` reads every name so.
 * - A name is ASCII letters, digits and `_`, and starts with no digit. The four languages agree on
 *   no more: Rust takes `XID_Start` and `XID_Continue` in NFC, Python reads them in NFKC,
 *   ECMAScript takes `ID_Start` and `ID_Continue` as they are written, and PHP any byte above 127.
 *   Which characters those are changes with the version of Unicode each reader was built with, so
 *   a name beyond ASCII is refused where it is numbered, and no call normalises anything.
 * - A text that is reported is cased by `words`, which ends a word at every character that is no
 *   ASCII letter or digit and leaves it out of the name. That is right of a full stop, a dash or a
 *   space, in ASCII or beyond it (`…`, `’`, `–`, a no-break space). A letter of any script, a
 *   number or a combining mark beyond ASCII is not left out: such a text is refused, with the
 *   first such character named. The marks are the crate's table, in `data.ts`. The letters and
 *   the numbers are the Unicode of the engine, and of the standard library in the crate: every
 *   character Unicode 6 has is answered alike by both.
 * - A scope holds {@link Scope.NAMES} names and a name is {@link Scope.LENGTH} bytes at most,
 *   unless its options say otherwise. A name that is taken tries each number in turn, so the bound
 *   on names is the bound on that work too.
 * - A scope does not nest: what an inner name hides differs in every language and place, so the
 *   names an inner scope must stay clear of are its `keeping`.
 *
 * ```ts
 * const scope = new Scope('rust', 'member');
 * scope.numbered('user_id', 'snake', 'user-id').name; // 'user_id'
 * scope.numbered('user_id', 'snake', 'userId').name; // 'user_id_2'
 * scope.reported('a.b', 'snake', 'a.b').name; // 'a_b'
 * scope.reported('a_b', 'snake', 'a_b'); // throws an Unnamed of kind 'taken', first 'a.b'
 * scope.reported('Type', 'snake', 'Type'); // throws an Unnamed of kind 'reserved'
 * ```
 */
export class Scope {
    /** How many names a scope holds where nothing else is asked for. */
    static readonly NAMES = 1024;
    /**
     * How many bytes a name is at most where nothing else is asked for: what a file's name is on
     * the file systems generated code is written to.
     */
    static readonly LENGTH = 255;

    readonly #taken: Roll;
    readonly #names: number;
    readonly #length: number;

    /**
     * A scope of the names of `place` in `language`.
     *
     * @throws RangeError where a bound of `options` is not a whole number from 0
     */
    constructor(language: Language, place: Place, options: ScopeOptions = {}) {
        const { names = Scope.NAMES, length = Scope.LENGTH } = options;
        for (const bound of [names, length]) {
            if (!(Number.isSafeInteger(bound) && bound >= 0)) {
                throw new RangeError(`a bound is a whole number from 0, not ${String(bound)}`);
            }
        }
        this.#taken = new Roll(language, place, options.folded === true, options.keeping);
        this.#names = names;
        this.#length = length;
    }

    /** The language its names are of. */
    get language(): Language {
        return this.#taken.language;
    }

    /** The place its names stand in. */
    get place(): Place {
        return this.#taken.place;
    }

    /** Whether two names that differ in the case of ASCII alone are one. */
    get folds(): boolean {
        return this.#taken.folds;
    }

    /**
     * Takes the name that `name` gives, which `source` is cased as in `casing`, with a number
     * after it where it is taken.
     *
     * The name is written as `identifier` writes one: with `_` before a digit it starts with, and
     * a word the language keeps as a raw identifier in Rust where one can be (`r#type`) and with
     * `_` after it elsewhere (`class_`), as one the caller keeps is. Where that name is taken, the
     * number is a word of its own after it, the first from 2 that frees it, joined as `casing`
     * joins a word: `user_id_2`, `userId2`, `UserId2`, and `V1_2` after a digit.
     *
     * @throws Unnamed of kind `empty` for a name of nothing, `malformed` for one that holds
     *   anything but ASCII letters, digits and `_` and for any in kebab case, `full` where the
     *   scope holds as many as it may, and `long` where the name written is longer than a name may
     *   be. Nothing is taken then.
     */
    numbered(name: string, casing: Casing, source: string): Named {
        written(name, source);
        if (casing === 'kebab') {
            throw new Unnamed({ kind: 'malformed', name, source });
        }
        if (this.#taken.size >= this.#names) {
            throw new Unnamed({ kind: 'full', source, most: this.#names });
        }
        const found = this.#taken.free(name, casing);
        if (found.name.length > this.#length) {
            throw new Unnamed({ kind: 'long', name: found.name, source, most: this.#length });
        }
        this.#taken.keep(found.name, source);
        return { name: found.name, wanted: found.yielded?.[0], first: found.yielded?.[1] };
    }

    /**
     * Takes the name that `text` is in `casing`, for `source`, or throws why it cannot be a name of
     * the scope and takes nothing: the scope is as it was, and the next call is answered as if this
     * one had not been made. Nothing is numbered and nothing respelled.
     *
     * The text is cased here, as `cased` cases one, so that every fault of a text is named in one
     * place: `a.b` and `a_b` are both `a_b` in snake case, and the second is refused with the
     * first's source beside its own.
     *
     * @throws Unnamed of the first kind that holds: `malformed` with the character `held` (the
     *   text holds a letter, a number or a combining mark beyond ASCII, which a name would leave
     *   out), `empty` (the text has no word), `malformed` (the name starts with a digit, or is in
     *   kebab case), `long`, `reserved`, `taken` (with the first source that took the name,
     *   whatever was refused since), `full`
     */
    reported(text: string, casing: Casing, source: string): Named {
        const held = lost(text);
        if (held !== undefined) {
            throw new Unnamed({ kind: 'malformed', name: text, source, held });
        }
        const name = cased(text, casing);
        if (name === '') {
            throw new Unnamed({ kind: 'empty', source });
        }
        if (casing === 'kebab' || /^\d/.test(name)) {
            throw new Unnamed({ kind: 'malformed', name, source });
        }
        if (name.length > this.#length) {
            throw new Unnamed({ kind: 'long', name, source, most: this.#length });
        }
        const key = this.#taken.key(name);
        if (isReserved(this.language, name, this.place) || this.#taken.keeps(key)) {
            throw new Unnamed({ kind: 'reserved', name, source });
        }
        const first = this.#taken.source(key);
        if (first !== undefined) {
            throw new Unnamed({ kind: 'taken', name, first, source });
        }
        if (this.#taken.size >= this.#names) {
            throw new Unnamed({ kind: 'full', source, most: this.#names });
        }
        this.#taken.keep(name, source);
        return { name, wanted: undefined, first: undefined };
    }
}

/** Refuses a `name` that is nothing, or that holds anything but ASCII letters, digits and `_`. */
function written(name: string, source: string): void {
    if (name === '') {
        throw new Unnamed({ kind: 'empty', source });
    }
    if (!/^\w+$/.test(name)) {
        throw new Unnamed({ kind: 'malformed', name, source });
    }
}
