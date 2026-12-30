// A glob, read once and matched against paths.

import { append, byteLength, longerThan, wellFormed } from '@nightworksio/lunarlight-shared';

import { type Accepts, type Captures, captured, walked } from './captures.ts';
import { ESCAPE, SLASH, readClass } from './class.ts';
import { GlobError } from './error.ts';
import { filled } from './fill.ts';
import { Options, type Settings } from './options.ts';
import { meets } from './overlap.ts';
import { type Read, type Token, isRun, token } from './tokens.ts';

/** What stands for any run of characters within one segment. */
const STAR = '*';
/** What stands for any one character of a segment. */
const ONE = '?';
/** The segment that stands for any number of segments. */
const DEEP = '**';
/** What opens a class, where classes are read. */
const OPEN = '[';
/** What opens a named slot, where slots are read. */
const SLOT_OPEN = '{';
/** What closes a named slot. */
const SLOT_CLOSE = '}';
/** What a slot's name is written with, asked of one character at a time. */
const NAMED = /\w/u;
/** What parts a slot's name from its form: `{name:word}`. */
const FORM = ':';
/** The form of a slot that is a word. */
const WORD = 'word';

/** Each token that holds nothing but its kind, made once. */
const STAR_TOKEN: Token = token('star');
const ONE_TOKEN: Token = token('one');
const REST_TOKEN: Token = token('rest');

/** The token of the character `character`. */
function itself(character: string): Token {
    return token('char', { character });
}

/** Where the run of characters a slot's name or form is written with, from `at` on, ends. */
function namedTo(characters: readonly string[], at: number): number {
    let end = at;
    for (let written = characters[end]; written !== undefined; written = characters[end]) {
        if (!NAMED.test(written)) {
            break;
        }
        end += 1;
    }
    return end;
}

/**
 * The token of the slot `characters` hold from `at`, just past its `{`, up to its `}`, a word where
 * its form is `word`, and the place past it; `unknown` where it has a name and another form, and
 * `undefined` where they hold no name and its `}`, or no form.
 */
function slot(
    characters: readonly string[],
    at: number,
): readonly [Token, number] | 'unknown' | undefined {
    const named = namedTo(characters, at);
    if (named === at) {
        return undefined;
    }
    const name = characters.slice(at, named).join('');
    if (characters[named] === SLOT_CLOSE) {
        return [token('slot', { name }), named + 1];
    }
    if (characters[named] !== FORM) {
        return undefined;
    }
    const formed = namedTo(characters, named + 1);
    if (formed === named + 1 || characters[formed] !== SLOT_CLOSE) {
        return undefined;
    }
    const form = characters.slice(named + 1, formed).join('');
    return form === WORD ? [token('word', { name }), formed + 1] : 'unknown';
}

/**
 * The token of the class `characters` hold from `on`, just past its `[`, and the place past it;
 * `undefined` where it never closes, and its `[` stands for itself.
 *
 * @throws {GlobError} where `settings` are strict, `unclosed` for a class that never closes, and
 * `backward` for a range whose end is below its start
 */
function classAt(
    characters: readonly string[],
    on: number,
    settings: Settings,
): readonly [Token, number] | undefined {
    const read = readClass(characters, on, settings.escapes);
    if (read === undefined) {
        if (settings.strict) {
            throw new GlobError('unclosed');
        }
        return undefined;
    }
    const [found, after] = read;
    if (settings.strict && found.backward()) {
        throw new GlobError('backward');
    }
    return [token('class', { class: found }), after];
}

/**
 * The token of the slot `characters` hold from `on`, just past its `{`, of a segment that starts
 * `offset` bytes into its glob, and the place past it; `undefined` where it is no slot, and its
 * `{` stands for itself.
 *
 * @throws {GlobError} where `settings` are strict, `unknown_form` for a slot of a form other than
 * `word`
 */
function slotAt(
    characters: readonly string[],
    on: number,
    offset: number,
    settings: Settings,
): readonly [Token, number] | undefined {
    const read = slot(characters, on);
    if (read !== 'unknown') {
        return read;
    }
    if (settings.strict) {
        // Where its `{` is in the glob: what of the segment is read, but the `{`.
        const before = byteLength(characters.slice(0, on - 1).join(''));
        throw new GlobError('unknown_form', offset + before);
    }
    return undefined;
}

/**
 * The token that `written`, of a segment's `characters` that starts `offset` bytes into its glob,
 * starts, read as `settings` say, and the place past it; `on` is the place just past `written`.
 *
 * @throws {GlobError} as {@link segment} says
 */
function stepOf(
    written: string,
    characters: readonly string[],
    on: number,
    offset: number,
    settings: Settings,
): readonly [Token, number] {
    if (written === STAR) {
        return [STAR_TOKEN, on];
    }
    if (written === ONE && settings.questions) {
        return [ONE_TOKEN, on];
    }
    if (written === ESCAPE && settings.escapes) {
        // A `\` that ends its segment escapes nothing, and stands for itself.
        return [itself(characters[on] ?? ESCAPE), on + 1];
    }
    if (written === OPEN && settings.classes) {
        return classAt(characters, on, settings) ?? [itself(written), on];
    }
    if (written === SLOT_OPEN && settings.slots) {
        return slotAt(characters, on, offset, settings) ?? [itself(written), on];
    }
    return [itself(written), on];
}

/**
 * The tokens of one segment, which starts `offset` bytes into its glob, read as `settings` say,
 * added to `tokens`.
 *
 * @throws {GlobError} where `settings` are strict, `unclosed` for a class that never closes,
 * `backward` for a range whose end is below its start, and `unknown_form` for a slot of a form
 * other than `word`
 */
function segment(text: string, offset: number, settings: Settings, tokens: Token[]): void {
    const characters = Array.from(text);
    let on = 0;
    for (let written = characters[on]; written !== undefined; written = characters[on]) {
        let step: Token;
        [step, on] = stepOf(written, characters, on + 1, offset, settings);
        // A run of stars is one star: both take the same runs.
        if (!(step === STAR_TOKEN && tokens.at(-1) === STAR_TOKEN)) {
            tokens.push(step);
        }
    }
}

/** The characters the tokens of `tokens` spell before the first that is no character. */
function spelt(tokens: readonly Token[]): string[] {
    const characters: string[] = [];
    for (const token of tokens) {
        if (token.kind !== 'char') {
            break;
        }
        characters.push(token.character);
    }
    return characters;
}

/**
 * A drive, such as `C:`, at the start of a text: a letter of ASCII and a `:`, which Windows reads
 * as a place on that drive whatever follows.
 */
const DRIVE = /^[A-Za-z]:/u;

/** `text` without the dots it ends with. */
function undotted(text: string): string {
    let end = text.length;
    while (text[end - 1] === '.') {
        end -= 1;
    }
    return text.slice(0, end);
}

/** Why `path`, read from a directory, does not stay below it, or nothing where it does. */
function leaves(path: string): 'absolute' | 'backslash' | 'parent' | undefined {
    if (DRIVE.test(path) || path.startsWith(SLASH) || path.startsWith(ESCAPE)) {
        return 'absolute';
    }
    if (path.includes(ESCAPE)) {
        return 'backslash';
    }
    return path.split(SLASH).includes('..') ? 'parent' : undefined;
}

/**
 * Whether `path`, read from a directory, stays below it.
 *
 * A path that stays below is relative, parted by `/`, and climbs through no `..`. One that starts
 * at the root of a file system, with `/` or `\` or a drive such as `C:`, leaves, and so does one
 * with a `..` segment, even where a segment before it would take it back: `a/../b` is refused
 * rather than worked out, since what `a` is, a link among them, is the file system's to say. A `\`
 * anywhere is refused, as one file system reads it as a separator and another as a character of a
 * name. Empty and `.` segments stay where they are, and are let through: {@link keptBelow} is for
 * a caller that passes them over.
 *
 * @throws {GlobError} the first of `absolute`, `backslash` and `parent` that `path` breaks, in that
 * order
 */
export function staysBelow(path: string): void {
    const kind = leaves(path);
    if (kind !== undefined) {
        throw new GlobError(kind);
    }
}

/**
 * The segments `path` keeps, where it stays below the directory it is read from: the path parted
 * by `/`, its empty and `.` segments passed over, so `./a//b/` keeps `a` and `b`.
 *
 * Passing them over can bring a path out that nobody checked: `./C:x` stays below as it is
 * written, and what it keeps, `C:x`, is a place on a drive that the `.` only hid. So the path is
 * held to {@link staysBelow} as it is written, and what it keeps is held to it too. What is
 * answered, joined by `/`, is then answered as itself when it is read again, which is what lets a
 * path be kept, sent and read back as the same file.
 *
 * A path that names the directory itself, `.` and `./` among them, and an empty one keep no
 * segment, and are answered as none: whether that is the directory, nothing or a mistake is the
 * caller's to say, which has the path as it was written.
 *
 * A caller that reads `\` as a separator as well writes each as `/` before it asks, so a root and
 * a `..` behind one are seen as they are.
 *
 * @throws {GlobError} the first of `absolute`, `backslash` and `parent` that `path` breaks as it
 * is written, in that order, and `absolute` where it breaks none and what it keeps starts with a
 * drive
 */
export function keptBelow(path: string): string[] {
    staysBelow(path);
    const kept = path.split(SLASH).filter((segment) => segment !== '' && segment !== '.');
    // A path as written holds no `..`, no `\` and no `/` first, and what it keeps holds none
    // either. A drive is the one thing a `.` can stand before, and it leaves only where it is
    // first.
    if (kept.slice(0, 1).some((first) => DRIVE.test(first))) {
        throw new GlobError('absolute');
    }
    return kept;
}

/**
 * A pattern over paths: `*` stands for any run of characters within one segment, `?` for any one
 * character of a segment, and a segment that is `**` alone for any number of segments.
 *
 * A path is matched whole, as it is written: segments are parted by `/`, case counts, and nothing
 * is normalised, so `./a` is not `a`. Every other character, `[`, `]`, `\`, `!` and `{` among them,
 * stands for itself, unless {@link Options.classes} reads `[...]` as a class,
 * {@link Options.escapes} reads `\` as an escape or {@link Options.slots} reads `{name}` as a named
 * slot. A leading `.` is a character like any other, so `*` and a class take `.env`.
 *
 * `**` is a deep segment only where it is a whole segment, and only with {@link Options.deep},
 * which is on by default, as gitignore reads it: `**` first is any directory, the root included,
 * between two segments any number of segments, none among them, last everything below, and alone
 * every path. Any other run of stars, `a**` or `***`, is one `*`.
 *
 * A glob holds at most {@link MOST_BYTES} of UTF-8, unless its {@link Limits} say otherwise.
 * Matching never backtracks: it walks the path once, keeping every place in the glob the path so
 * far can have reached, so it takes time in proportion to the glob's length times the path's,
 * whatever the glob holds. A named slot keeps a place for each place it may have started at, so it
 * costs as many times more as {@link Limits.mostSlot} says; a word, `{name:word}`, costs what a `*`
 * costs. A half of a character, which no UTF-8
 * holds, is read as U+FFFD, in a glob and in a path, as Rust holds a string.
 */
export class Glob {
    readonly #written: string;
    readonly #read: Read;
    readonly #bytes: number;
    readonly #base: string;
    readonly #depth: number | undefined;
    readonly #product: number;

    private constructor(
        written: string,
        read: Read,
        base: string,
        depth: number | undefined,
        product: number,
    ) {
        this.#written = written;
        this.#read = read;
        this.#bytes = byteLength(written);
        this.#base = base;
        this.#depth = depth;
        this.#product = product;
    }

    /**
     * The path glob `text`, read with `new Options()`.
     *
     * @throws {GlobError} `too_long` where it is longer than {@link MOST_BYTES}
     */
    static new(text: string): Glob {
        return Glob.with(text, new Options());
    }

    /**
     * The glob `text`, read as `options` say.
     *
     * @throws {GlobError} `too_long` where it is longer than its limits take, where it is confined,
     * the reason it leaves its root, and where it is strict, a class that is written wrongly or a
     * slot of a form other than `word`
     */
    static with(text: string, options: Options): Glob {
        const settings = options.settings();
        const most = settings.limits.mostBytes();
        if (longerThan(text, most)) {
            throw new GlobError('too_long', byteLength(text), most);
        }
        if (settings.confined) {
            staysBelow(text);
        }
        const written = wellFormed(text);
        const tokens: Token[] = [];
        const read: Read = {
            tokens,
            segments: settings.segments,
            confined: settings.confined,
            slot: settings.limits.mostSlot(),
        };
        const product = settings.limits.mostProduct();
        if (!settings.segments) {
            segment(written, 0, settings, tokens);
            return new Glob(written, read, spelt(tokens).join(''), undefined, product);
        }
        const segments = written.split(SLASH);
        const literal: string[] = [];
        let wild = false;
        let deep = false;
        // Whether a segment is a deep `**`.
        const leaps = (piece: string | undefined) => settings.deep && piece === DEEP;
        // Where the next segment starts in the glob, in bytes.
        let start = 0;
        for (const [at, piece] of segments.entries()) {
            const offset = start;
            start += byteLength(piece) + 1;
            // The `/` before this segment, unless the `**/` before it took it.
            if (at > 0 && !leaps(segments[at - 1])) {
                tokens.push(itself(SLASH));
            }
            if (leaps(piece)) {
                deep = true;
                wild = true;
                append(
                    tokens,
                    at === segments.length - 1
                        ? [REST_TOKEN]
                        : [token('skip', { past: tokens.length + 3 }), REST_TOKEN, itself(SLASH)],
                );
                continue;
            }
            const from = tokens.length;
            segment(piece, offset, settings, tokens);
            const characters = spelt(tokens.slice(from));
            wild ||= characters.length !== tokens.length - from;
            if (!wild) {
                literal.push(characters.join(''));
            }
        }
        return new Glob(
            written,
            read,
            literal.join(SLASH),
            deep ? undefined : segments.length,
            product,
        );
    }

    /** The glob, as it is written. */
    toString(): string {
        return this.#written;
    }

    /**
     * Whether it holds no wildcard, so that it matches one path alone: the path written as the glob
     * is, or, with escapes, as its characters spell it once each escape is read.
     */
    isLiteral(): boolean {
        return this.#read.tokens.every((token) => token.kind === 'char');
    }

    /**
     * How many characters every path it matches holds as the glob writes them: each character that
     * stands for itself, an escaped one as the character it escapes, and each `/` that parts two
     * segments, but the `/` after a deep `**`, which a path may not hold. A wildcard and a class
     * count none. Beside {@link Glob.isLiteral}, it says how narrow a glob is: `src/*.rs` holds
     * seven, and `*.rs` three.
     */
    literalCharacters(): number {
        const tokens = this.#read.tokens;
        // The `/` of a deep `**` is the last of the three tokens it is read into, after its skip.
        return tokens.filter(
            (token, at) => token.kind === 'char' && tokens[at - 2]?.kind !== 'skip',
        ).length;
    }

    /**
     * Whether a path matches both this glob and `other`: worked out exactly, by walking the two
     * globs side by side over every character either could take, so it takes time in proportion to
     * the product of their lengths, memory in proportion to the length of `other`, and never tries a
     * path.
     *
     * It judges by what each glob's wildcards and classes take: two confined globs that would share
     * only a path that leaves their root are said to overlap, a named slot is a `*`, whatever a
     * predicate would refuse and however long its text, and a glob read over a name is compared
     * with one read over segments as each reads a `/`. Where the product of their lengths in bytes,
     * each one more, is past the lower of their {@link Limits.mostProduct}, they are said to overlap
     * without being compared: the cautious answer.
     */
    overlaps(other: Glob): boolean {
        const product = (this.#bytes + 1) * (other.#bytes + 1);
        return product > Math.min(this.#product, other.#product) || meets(this.#read, other.#read);
    }

    /**
     * The directory every path it matches is in or is: its segments before the first that holds a
     * wildcard, `src` of `src/**\/*.rs`, and the whole glob where it holds none. Empty where its
     * first segment holds one. A class is a wildcard, and an escape is the character it escapes. A
     * walk that looks for its paths starts here.
     */
    base(): string {
        return this.#base;
    }

    /**
     * How many segments every path it matches has, or `undefined` where a deep `**` lets a path have
     * any number, or the glob is read over a name. A walk that looks for its paths goes no deeper.
     */
    depth(): number | undefined {
        return this.#depth;
    }

    /**
     * Whether the whole of `path` matches it. A confined glob matches no path that leaves its root,
     * as {@link staysBelow} says. A named slot takes any text a `*` would, of at most
     * {@link Limits.mostSlot} bytes, and a word the whole run up to white space, a `/` or the end.
     */
    matches(path: string): boolean {
        return this.#walked(path)[0];
    }

    /**
     * Whether some path that begins with `beginning` could match, that text itself among them: what
     * is left to write may still bring it there. A walk of a directory asks it of each directory
     * with a `/` after it, and passes over one that leads to no path the glob matches; and a caller
     * that knows a name and not yet its version asks it of `name@`.
     *
     * It takes the time a match takes. It judges by what the glob's wildcards and classes take, and
     * errs towards saying that one could: a named slot is a `*`, whatever a predicate would refuse
     * and however long its text, and so is a word, whatever follows it. A confined glob matches
     * nothing that begins outside its root: with `/`, a `\`, a drive, or a segment `..` with a `/`
     * after it, as a `..` that ends the text may yet be the beginning of a name.
     */
    couldMatch(beginning: string): boolean {
        const { tokens, segments, confined } = this.#read;
        // The last segment is not whole yet, so the dots it ends with say nothing.
        if (confined && leaves(undotted(beginning)) !== undefined) {
            return false;
        }
        // No path goes past a class that takes no character at all, such as `[z-a]`, and nothing
        // leaps over a class, so a glob that holds one matches nothing, whatever a path begins with.
        const blocked = tokens.some(
            (token) => token.kind === 'class' && token.class.set(segments).length === 0,
        );
        return !blocked && this.#reached(beginning)[0].includes(1);
    }

    /**
     * Whether the whole of `path` matches, and how many steps the walk took to say so: each
     * character it read, and each place it reached, as many times as it was, every slot's text
     * accepted.
     */
    #walked(path: string): readonly [boolean, number] {
        const { tokens, confined } = this.#read;
        if (confined && leaves(path) !== undefined) {
            return [false, 0];
        }
        // A slot's bound is kept by where it started, and a word's end by the character after it,
        // which only the walk that captures holds.
        if (tokens.some((token) => token.kind === 'slot' || token.kind === 'word')) {
            return walked(this.#read, wellFormed(path));
        }
        const [reached, steps] = this.#reached(path);
        return [reached[tokens.length] === 1, steps];
    }

    /**
     * Every place in the glob that a path which begins with `text` can have reached once `text` is
     * read, the place past the last token being the end, none where no path that begins so matches;
     * and how many steps the walk took. A slot and a word are walked as a star is, whatever bounds
     * them.
     */
    #reached(text: string): readonly [Uint8Array, number] {
        const { tokens, segments } = this.#read;
        let steps = 0;
        let reached = new Uint8Array(tokens.length + 1);
        let next = new Uint8Array(tokens.length + 1);
        reached[0] = 1;
        skipEmpty(tokens, reached);
        for (const character of wellFormed(text)) {
            steps += 1 + advance(tokens, segments, character, reached, next);
            [reached, next] = [next, reached];
            // A path that leaves the glob reaches nothing more, and the rest of it is not read.
            if (!reached.includes(1)) {
                break;
            }
        }
        return [reached, steps];
    }

    /**
     * What each wildcard took of `path`, where the whole of it matches, as {@link Glob.matches}
     * says: each wildcard, the first first, takes as little as the rest of the glob lets it, so
     * `*.*` over `a.b.c` takes `a` and `b.c`, and `**\/*.md` over `docs/a.md` takes `docs/` and `a`.
     * A named slot takes what a `*` would; {@link Glob.capturesWith} asks a predicate of it. A word
     * takes the whole run up to white space, a `/` over paths, or the end.
     */
    captures(path: string): Captures | undefined {
        return this.capturesWith(path, () => true);
    }

    /**
     * What each wildcard took of `path`, as {@link Glob.captures} says, where each named slot takes
     * only a text that `accepts` accepts, asked with a {@link Candidate}: the slot's name, the text,
     * and what of the path follows it. `lang/{locale}/*.php` matches `lang/nl/auth.php` where
     * `accepts` takes `nl` for `locale`. A slot is tried from its shortest text on, so a predicate
     * that takes a run only where white space or the end follows it has the slot take the whole
     * run. A word is never asked: it takes the whole run up to white space, a `/` over paths, or
     * the end, whatever `accepts` would say.
     *
     * It walks the path once, never backtracking, so it takes time in proportion to the glob's
     * length times the path's, and for each slot {@link Limits.mostSlot} times more: a slot keeps a
     * place for each place it may have started at, as the predicate is asked of where it started,
     * so where the bound is as long as the path, the time is the glob's length times the square of
     * the path's. `accepts` is asked at most once for each slot and each text of at most that many
     * bytes the slot may take. A word costs what a `*` costs, so a glob of words and other
     * wildcards alone is matched in time in proportion to its length times the path's.
     */
    capturesWith(path: string, accepts: Accepts): Captures | undefined {
        if (this.#read.confined && leaves(path) !== undefined) {
            return undefined;
        }
        return captured(this.#read, wellFormed(path), accepts);
    }

    /**
     * @internal How many steps the walk that matches `path` took: each character it read, and each
     * place it reached, as many times as it was, every slot's text accepted. What the tests hold
     * the walk's time to.
     */
    steps(path: string): number {
        return this.#walked(path)[1];
    }

    /**
     * The path this glob matches whose wildcards take what `captures` took, each slot named in
     * `values` taking the value given for its name instead: `docs/{locale}/**`, filled from its
     * captures of `docs/en/a/b.md` with `{ locale: 'nl' }`, is `docs/nl/a/b.md`.
     *
     * The wildcard at each place takes the text of the capture at the same place, whatever
     * wildcard took it, so captures of another glob with its wildcards in the same order write a
     * path for this one. Where there are fewer captures than wildcards, a `*`, a deep segment or a
     * slot left without one takes nothing; a `?`, a class or a word cannot. Each text is held to
     * what its wildcard takes, so the path written is one the glob matches, and a confined glob
     * writes none that leaves its root. A predicate the captures were held to is not asked again.
     *
     * @throws {GlobError} at the first wildcard that cannot be written: `unfilled` for a `?`, a
     * class or a word no capture or value gives a text, `slash` for a text with a `/` given a
     * wildcard within a segment, `slot_too_long` for one longer than a slot takes, and `untaken`
     * for any other text its wildcard does not take, a word's among them where it is empty, holds
     * white space, or the path written goes on from it; where the glob is confined, the reason the
     * path written leaves its root
     */
    fill(captures: Captures, values: Readonly<Record<string, string>> = {}): string {
        // A half of a character in a value is written as U+FFFD, as a path is read.
        const written = wellFormed(filled(this.#read, captures, values));
        if (this.#read.confined) {
            staysBelow(written);
        }
        return written;
    }
}

/**
 * Marks in `next`, cleared first, each place of `tokens` a path at the places `reached` marks comes
 * to as it takes `character`, read over segments where `segments` says, and each place past those
 * that takes nothing; and how many places it read to say so.
 */
function advance(
    tokens: readonly Token[],
    segments: boolean,
    character: string,
    reached: Uint8Array,
    next: Uint8Array,
): number {
    let steps = 0;
    next.fill(0);
    const within = !segments || character !== SLASH;
    for (const [at, token] of tokens.entries()) {
        if (reached[at] !== 1) {
            continue;
        }
        steps += 1;
        if (token.kind === 'rest' || (within && isRun(token))) {
            next[at] = 1;
        }
        // A token of another step holds no character, and a class that takes nothing.
        if (
            token.character === character ||
            (token.kind === 'one' && within) ||
            token.class.takes(character, segments)
        ) {
            next[at + 1] = 1;
        }
    }
    skipEmpty(tokens, next);
    return steps;
}

/**
 * Adds to `reached` every place past a token that may take nothing. Each such token leads only to
 * places after it, so one pass from the first place to the last finds them all.
 */
function skipEmpty(tokens: readonly Token[], reached: Uint8Array): void {
    for (const [at, token] of tokens.entries()) {
        if (reached[at] === 1 && (isRun(token) || token.kind === 'skip')) {
            reached[at + 1] = 1;
        }
        if (reached[at] === 1 && token.kind === 'skip') {
            reached[token.past] = 1;
        }
    }
}
