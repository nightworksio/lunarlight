// A pattern a value is written by: printf's, and a date's in the letters of `strftime`, of ICU and
// Java, and of PHP.

import { ALNUM, Cursor, DIGITS, LETTERS, isLetterOrDigit } from './written.ts';

/** What a pattern writes: a date or a time, or the arguments of printf. */
export type PatternKind = 'date' | 'printf';

/** The conversions of C's `printf`, and Objective-C's `@`. */
export const PRINTF_CONVERSIONS = 'diouxXeEfFgGaAcspn@';

/** The flags of a printf directive. */
const PRINTF_FLAGS = "-+ 0#'";

/** The conversions of `strftime`, the literal `%` among them. */
export const STRFTIME_CONVERSIONS = 'aAbBcCdDeFgGhHIjklmMnpPrRsStTuUVwWxXyYzZ+%';

/** The flags glibc takes between the `%` and the conversion. */
const STRFTIME_FLAGS = '-_0^#';

/** The letters of a date pattern of ICU and Java that this reads. */
export const ICU_LETTERS = 'GyYuQqMLwWdDFEecahHKkmsSzZOvVXx';

/**
 * Those of {@link ICU_LETTERS} that are a year, a month, a day, an hour, a minute or a second: a
 * date pattern holds two of them.
 */
export const ICU_CORE = 'yYMLdDhHKkmsS';

/** The letters of PHP's `date()`. */
export const PHP_LETTERS = 'dDjlNSwzWFmMntLoYyaABgGhHisuveIOPpTZcrU';

/** Those of {@link PHP_LETTERS} that are a year, a month, a day, an hour, a minute or a second. */
export const PHP_CORE = 'YymndjHGhgis';

/**
 * The pattern `text` is, where it is one and nothing else.
 *
 * A sentence with a placeholder in it, `Hello %s`, is prose, and so each reader takes only a text
 * that is directives and the marks between them. `%d` is a day to `strftime` and a number to
 * printf; printf is asked first, so a text only printf's conversions are in is printf's.
 */
export function pattern(text: string): PatternKind | undefined {
    if (isPrintf(text)) {
        return 'printf';
    }
    return isStrftime(text) || isIcu(text) || isPhp(text) ? 'date' : undefined;
}

/**
 * Whether `text` is printf directives, `%s`, `%1$s`, `%-5.2f`, with no letter and no digit
 * between them.
 */
function isPrintf(text: string): boolean {
    let found = false;
    let [at, resume] = [0, 0];
    for (const character of text) {
        const here = at;
        at += character.length;
        if (here < resume) {
            continue;
        }
        // A `%` that starts no directive is a mark like any other.
        const end = character === '%' ? directive(text, at) : undefined;
        if (end !== undefined) {
            found = true;
            resume = end;
        } else if (isLetterOrDigit(character)) {
            return false;
        }
    }
    return found;
}

/**
 * Where the printf directive ends whose `%` is just before the code unit `at` of `text`, where it
 * is one: `%%`, or an argument's position, flags, a width, a precision, a length and a
 * conversion, each but the last left out at will.
 */
function directive(text: string, at: number): number | undefined {
    const cursor = new Cursor(text, at);
    if (cursor.eat('%')) {
        return cursor.place();
    }
    // Digits first are a position where a `$` follows them, and a zero flag and a width where
    // none does.
    const leading = cursor.eatWhile(DIGITS);
    if (leading === 0 || cursor.eat('$')) {
        cursor.eatWhile(PRINTF_FLAGS);
        if (!cursor.eat('*')) {
            cursor.eatWhile(DIGITS);
        }
    }
    if (cursor.eat('.') && !cursor.eat('*')) {
        cursor.eatWhile(DIGITS);
    }
    if (cursor.eat('h')) {
        cursor.eat('h');
    } else if (cursor.eat('l')) {
        cursor.eat('l');
    } else {
        cursor.eat('Lqjzt');
    }
    return cursor.eat(PRINTF_CONVERSIONS) ? cursor.place() : undefined;
}

/**
 * Whether `text` is `strftime` directives, `%Y-%m-%d`, with nothing between them but marks,
 * characters beyond ASCII and the `T` and `Z` of an ISO 8601 date.
 *
 * One of the directives is none of printf's. A text whose directives are all printf's too comes
 * here only with a letter between them, and is a sentence with placeholders in it.
 */
function isStrftime(text: string): boolean {
    let own = false;
    let [at, resume] = [0, 0];
    for (const character of text) {
        const here = at;
        at += character.length;
        if (here < resume) {
            continue;
        }
        if (character === '%') {
            const cursor = new Cursor(text, at);
            own ||= directive(text, at) === undefined;
            cursor.eat(STRFTIME_FLAGS);
            cursor.eat('EO');
            if (!cursor.eat(STRFTIME_CONVERSIONS)) {
                return false;
            }
            resume = cursor.place();
        } else if (ALNUM.includes(character) && character !== 'T' && character !== 'Z') {
            return false;
        }
    }
    return own;
}

/**
 * Whether `text` is a date pattern of ICU and Java: runs of one letter each, `yyyy-MM-dd`, with
 * marks, characters beyond ASCII and quoted text between them.
 *
 * Nearly every letter is a pattern letter, so `add` and `my` would be patterns by the letters
 * alone. A text is one only where no letter starts two runs, two runs that touch are both of two
 * letters or more (`yyyyMMdd`, not `my`), two runs are of {@link ICU_CORE} and one run is of two
 * letters or more.
 */
function isIcu(text: string): boolean {
    const fields: Fields = { seen: '', core: 0, long: false, touching: 0 };
    // Quoted text runs to the next quote, and stands for itself.
    let quoted = false;
    for (const run of runsOf(text)) {
        if (run === "'") {
            quoted = !quoted;
            fields.touching = 0;
        } else if (!quoted && !takes(fields, run)) {
            return false;
        }
    }
    return !quoted && fields.core >= 2 && fields.long;
}

/** What a reader of an ICU pattern holds between two runs of it. */
interface Fields {
    /** The letters that started a run. */
    seen: string;
    /** How many runs are of {@link ICU_CORE}. */
    core: number;
    /** Whether a run is of two letters or more. */
    long: boolean;
    /** The length of the run of letters that ends just before this place, or 0 where none does. */
    touching: number;
}

/**
 * The runs of `text`: each ASCII letter with those of its own that follow it, and every other
 * character alone.
 */
export function runsOf(text: string): string[] {
    const starts: number[] = [];
    let at = 0;
    let before = '';
    for (const character of text) {
        // A run is cut from the text once, where it ends, however long it is.
        if (character !== before || !LETTERS.includes(character)) {
            starts.push(at);
        }
        before = character;
        at += character.length;
    }
    return starts.map((start, next) => text.slice(start, starts[next + 1]));
}

/**
 * Whether `run` may stand where it does in an ICU pattern, with what `fields` holds of the runs
 * before it, which then hold it too. A digit never may, and a mark always.
 */
function takes(fields: Fields, run: string): boolean {
    const unit = run.charAt(0);
    if (!LETTERS.includes(unit)) {
        fields.touching = 0;
        return !DIGITS.includes(unit);
    }
    const apart = fields.touching === 0 || (fields.touching >= 2 && run.length >= 2);
    if (!(apart && ICU_LETTERS.includes(unit) && !fields.seen.includes(unit))) {
        return false;
    }
    fields.seen += unit;
    fields.core += ICU_CORE.includes(unit) ? 1 : 0;
    fields.long ||= run.length >= 2;
    fields.touching = run.length;
    return true;
}

/**
 * Whether `text` is a format of PHP's `date()`: single letters, `Y-m-d H:i`, with marks,
 * characters beyond ASCII and characters after a backslash between them.
 *
 * Every letter is a format letter here too, so a text is one only where no two letters touch,
 * none is there twice and two are of {@link PHP_CORE}. A format written without marks, `Ymd`, is
 * a word to this reader.
 */
function isPhp(text: string): boolean {
    let seen = '';
    let core = 0;
    let [touching, escaped] = [false, false];
    for (let at = 0; at < text.length; at += 1) {
        const unit = text.charAt(at);
        if (escaped) {
            escaped = false;
            touching = false;
        } else if (unit === '\\') {
            escaped = true;
        } else if (LETTERS.includes(unit)) {
            if (touching || !PHP_LETTERS.includes(unit) || seen.includes(unit)) {
                return false;
            }
            seen += unit;
            core += PHP_CORE.includes(unit) ? 1 : 0;
            touching = true;
        } else if (DIGITS.includes(unit)) {
            return false;
        } else {
            touching = false;
        }
    }
    return !escaped && core >= 2;
}
