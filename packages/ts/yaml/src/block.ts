// Text written over a block as a block of the same mark, where one can hold it, as the Rust crate's
// edit writes it.
//
// An author who wrote a value as a block, a `|` or a `>` and its lines below it, chose to read it as
// lines, so a new text is written the same way: at the column the block's lines stood at, with the
// line end that follows it, and with the comment after its mark where it has one.
//
// The chomping indicator is the one that says how the new text ends: `-` for no line end, none for
// one, `+` for more. The indentation indicator the block was written with is kept. One is written
// where the text's first line that holds anything starts with a space, which would otherwise be read
// as indentation, or with a tab, which some readers refuse where they look for the indentation
// themselves.
//
// A folded block, after `>`, reads the end of one line before another as a space, and each empty
// line between the two as a line end. So a line end between two lines is written as one more than
// the text has. Beside a line that starts with a space or a tab, and before the first line that
// holds anything, a folded block keeps each line end as it is, and so does this writer.
//
// A block cannot hold every text. A carriage return in it would read back as a line feed, and a
// character that does not stand as itself cannot be written at all. Nor is a block written where
// how it reads depends on what this writer does not know: where the block is not a value of a
// block mapping or an item of a block sequence whose `-` is on its line, as the document's own
// value is, since an indentation indicator counts from the column of what holds the block and
// readers count differently for a document's own value; where an indicator would pass 9; where
// blank lines after the block would join a text that keeps its last line ends; and where a line
// that is none of its own follows a block of no lines, a comment or a tab deeper than what holds it
// or a tab right after its header, which a reader takes for its first line or refuses. Such a text
// is written as any other is.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { stands } from './spell.ts';

/** How far a block of no lines writes its lines past what holds it. */
const STEP = 2;

/** What may follow a block's mark: its chomping indicator and its indentation indicator. */
const INDICATORS = '+-123456789';

/**
 * Where the characters from the target's start to its block's last line end, and the block that
 * takes their place, or nothing where a block cannot hold `value` there. `mark` is where the
 * block's `|` or `>` is, `holder` the column of what holds it, and `ending` the text's line end,
 * which the block is written with where no line end follows it.
 */
export function block(
    chars: readonly string[],
    mark: number,
    holder: number | undefined,
    value: string,
    ending: string,
): readonly [number, string] | undefined {
    if (holder === undefined || !value.split('\n').every(stands)) {
        return undefined;
    }
    const header = headerEnd(chars, mark);
    const digit = chars
        .slice(mark + 1, header)
        .find((character) => character !== '+' && character !== '-');
    let indent = digit === undefined ? undefined : Number(digit);
    const line = lineStop(chars, header);
    // A block of no lines says nothing of where its lines start.
    const column =
        indent === undefined ? (detected(chars, line, holder) ?? holder + STEP) : holder + indent;
    const end = lastLine(chars, line, column) ?? line;
    const body = trimmedEnd(value, '\n');
    const breaks = value.length - body.length;
    const lines = body === '' ? [] : body.split('\n');
    const folded = chars[mark] === '>';
    // A first line that starts with white space could be read as indentation, so the block says its
    // indentation: one written with an indicator says it already, and it is the same.
    if (/^\n*[ \t]/u.test(body)) {
        indent = column - holder;
        if (indent > 9) {
            return undefined;
        }
    }
    if (misread(chars, end, holder, lines.length, breaks)) {
        return undefined;
    }
    const kept = chomping(breaks, lines.length);
    // The block's line ends are of the kind that follows it, so the last of them meets it as two: a
    // `\r` written before a `\n` would read as one line end with it, and lose a line the text keeps.
    const after = followed(chars, end) ?? ending;
    let written = `${folded ? '>' : '|'}${indent ?? ''}${kept}${chars.slice(header, line).join('')}`;
    written += indented(folded ? unfolded(lines) : lines, column, after);
    // The line end after the block's last line is the text's own, and is the text's last break; a
    // block of no lines has none of its own. At the end of the text, a reader counts the line end
    // the block's last line does not have, but not an empty line after it: the line end that would
    // follow the block, and end the last of them, is written.
    const extra = lines.length === 0 ? breaks : Math.max(0, breaks - 1);
    written += after.repeat(extra + (end === chars.length && extra > 0 ? 1 : 0));
    return [end, written];
}

/**
 * Whether a block of `lines` lines whose text ends in `breaks` line ends would read otherwise for
 * what follows it after `end`: a line taken for the first of a block of none, or blank lines taken
 * for more of the line ends it keeps.
 */
function misread(
    chars: readonly string[],
    end: number,
    holder: number,
    lines: number,
    breaks: number,
): boolean {
    if (lines === 0 && borrows(chars, end, holder)) {
        return true;
    }
    return (breaks > 1 || (breaks === 1 && lines === 0)) && blankAfter(chars, end);
}

/**
 * Whether a block of no lines that ends at `end`, held at `holder`, would be read from a line of
 * the text after it, which is none of its own.
 *
 * A reader takes the column of a block's lines from the first line after its header that holds
 * more than spaces, where the block does not say it, and refuses that line where the block does and
 * it stands less deep than it says but deeper than what holds the block. It refuses a tab that
 * starts the line after the header whatever the block says.
 */
function borrows(chars: readonly string[], end: number, holder: number): boolean {
    const [next] = lines(chars, end);
    return next?.[1].startsWith('\t') === true || detected(chars, end, holder) !== undefined;
}

/** The line end at `end`, which follows the block's last line, or nothing at the end of the text. */
function followed(chars: readonly string[], end: number): string | undefined {
    if (chars[end] === '\r') {
        return chars[end + 1] === '\n' ? '\r\n' : '\r';
    }
    return chars[end] === '\n' ? '\n' : undefined;
}

/** The lines a folded block reads `lines` from: an empty line more between two that it would join. */
function unfolded(lines: readonly string[]): string[] {
    const written: string[] = [];
    // Whether the last line that holds anything is one a block joins.
    let joins = false;
    for (const line of lines) {
        if (line !== '') {
            const folds = !/^[ \t]/u.test(line);
            if (joins && folds) {
                written.push('');
            }
            joins = folds;
        }
        written.push(line);
    }
    return written;
}

/**
 * Where the header after the block's mark at `mark` ends: past two indicators at most, which the
 * reader checked.
 */
export function headerEnd(chars: readonly string[], mark: number): number {
    let header = mark + 1;
    for (const character of chars.slice(mark + 1, mark + 3)) {
        if (!INDICATORS.includes(character)) {
            break;
        }
        header++;
    }
    return header;
}

/**
 * The chomping indicator that keeps `breaks` line ends after a block of `count` lines: `-` strips
 * every one, none clips them to one, and `+` keeps them all.
 */
function chomping(breaks: number, count: number): string {
    if (breaks === 0) {
        return '-';
    }
    return breaks === 1 && count > 0 ? '' : '+';
}

/** `lines` at `column`, each after `ending`, an empty one as its line end alone. */
function indented(lines: readonly string[], column: number, ending: string): string {
    let written = '';
    for (const each of lines) {
        written += ending + (each === '' ? '' : ' '.repeat(column) + each);
    }
    return written;
}

/** Where the line that `from` is on ends: at its line end, or at the end of `chars`. */
export function lineStop(chars: readonly string[], from: number): number {
    let at = from;
    while (at < chars.length && chars[at] !== '\n' && chars[at] !== '\r') {
        at++;
    }
    return at;
}

/** The lines from character `from`, a line end before each, with where each starts. */
function* lines(chars: readonly string[], from: number): Generator<readonly [number, string]> {
    let at = from;
    for (;;) {
        const pair = chars[at] === '\r' && chars[at + 1] === '\n';
        if (!pair && chars[at] !== '\n' && chars[at] !== '\r') {
            return;
        }
        const start = at + (pair ? 2 : 1);
        at = lineStop(chars, start);
        yield [start, chars.slice(start, at).join('')];
    }
}

/** How many spaces `line` starts with. */
function margin(line: string): number {
    return line.length - line.replace(/^ +/u, '').length;
}

/**
 * The column the block whose header line ends at `line` writes its lines at, as a reader detects
 * it: that of its first line holding more than spaces. Nothing where it has no such line, its first
 * being one that stands no deeper than what holds the block, at `holder`, and so ends it.
 */
function detected(chars: readonly string[], line: number, holder: number): number | undefined {
    for (const [, each] of lines(chars, line)) {
        if (margin(each) < each.length) {
            const column = margin(each);
            return column > holder ? column : undefined;
        }
    }
    return undefined;
}

/**
 * Where the block whose header line ends at `line`, its lines at `column`, ends: past the last of
 * its lines that holds more than its margin. Nothing where it has none. A line of spaces alone
 * deeper than the margin is one of its lines, and a blank line one only where a line of it follows.
 */
function lastLine(chars: readonly string[], line: number, column: number): number | undefined {
    let last: number | undefined;
    for (const [start, each] of lines(chars, line)) {
        if (each.length > column && margin(each) >= column) {
            last = start + Array.from(each).length;
        } else if (margin(each) < each.length) {
            break;
        }
    }
    return last;
}

/** Whether the line after the one that ends at `end` is blank, and so would join a kept text. */
function blankAfter(chars: readonly string[], end: number): boolean {
    const after = lines(chars, end).next();
    if (after.done === true) {
        return false;
    }
    const [start, each] = after.value;
    return start < chars.length && /^[ \t]*$/u.test(each);
}
