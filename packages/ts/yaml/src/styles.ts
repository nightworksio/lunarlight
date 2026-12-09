// The scalars of YAML as they are written: in a block, in quotes, and plain.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

import type { Cursor } from './cursor.ts';
import {
    asHex,
    isBlankOrBreakz,
    isBreak,
    isBreakz,
    isFlow,
    isHex,
    isYamlNonBreak,
} from './input.ts';
import { type Marker, type ScalarStyle, ScanError, type Token } from './tokens.ts';

/** How a block scalar's last line breaks are kept. */
type Chomping = 'strip' | 'clip' | 'keep';

/**
 * A block scalar's text so far, and what it has read past it: the line break that ended its last
 * content line, the empty lines after that, and whether that line began with white space.
 */
interface BlockText {
    text: string;
    leadingBreak: string;
    trailingBreaks: string;
    leadingBlank: boolean;
}

/** A literal or a folded scalar, in a block whose indentation is `blockIndent`. */
export function scanBlockScalar(cursor: Cursor, literal: boolean, blockIndent: number): Token {
    const start = cursor.mark;
    const style: ScalarStyle = literal ? 'literal' : 'folded';
    const block: BlockText = {
        text: '',
        leadingBreak: '',
        trailingBreaks: '',
        leadingBlank: false,
    };
    const input = cursor.input;
    // `|` or `>`
    cursor.skipNonBlank();
    const [chomping, indent] = scanBlockScalarHeader(cursor, start, blockIndent, block);
    // The text ends with no content, as `- |+` does.
    if (input.nextIsZ()) {
        const text = keptOfEmptyBlockScalar(cursor, start, chomping, block.trailingBreaks);
        return { span: { start, end: cursor.mark }, type: { kind: 'Scalar', style, text } };
    }
    if (cursor.mark.col < indent && cursor.mark.col > blockIndent) {
        throw new ScanError(cursor.mark, 'wrongly indented line in block scalar');
    }
    while (cursor.mark.col === indent && isYamlNonBreak(input.peek())) {
        // A document marker ends the scalar, whether it starts another document or not.
        if (indent === 0 && input.nextIsDocumentIndicator()) {
            break;
        }
        scanBlockScalarLine(cursor, literal, indent, block);
    }
    if (chomping !== 'strip') {
        block.text += block.leadingBreak;
    }
    if (chomping === 'keep') {
        block.text += block.trailingBreaks;
    }
    return { span: { start, end: cursor.mark }, type: { kind: 'Scalar', style, text: block.text } };
}

/**
 * Reads a block scalar's header to the end of its line, then its leading line breaks and the
 * indentation an indicator gives or, where none does, its first lines show. The chomping and the
 * indentation indicators may come in either order.
 */
function scanBlockScalarHeader(
    cursor: Cursor,
    start: Marker,
    blockIndent: number,
    block: BlockText,
): [Chomping, number] {
    const input = cursor.input;
    let chomping: Chomping = 'clip';
    let increment = 0;
    if (input.peek() === '+' || input.peek() === '-') {
        chomping = scanChomping(cursor);
        if (input.nextIsDigit()) {
            increment = scanIndentationIndicator(cursor, start);
        }
    } else if (input.nextIsDigit()) {
        increment = scanIndentationIndicator(cursor, start);
        if (input.peek() === '+' || input.peek() === '-') {
            chomping = scanChomping(cursor);
        }
    }
    cursor.skipWsToEol('yes');
    if (!input.nextIsBreakz()) {
        throw new ScanError(
            start,
            'while scanning a block scalar, did not find expected comment or line break',
        );
    }
    if (input.nextIsBreak()) {
        cursor.skipBreak();
    }
    if (input.peek() === '\t') {
        throw new ScanError(start, 'a block scalar content cannot start with a tab');
    }
    // The leading line breaks, and the indentation where no indicator gave it.
    if (increment === 0) {
        return [chomping, skipBlockScalarFirstLineIndent(cursor, blockIndent, block)];
    }
    const indent = blockIndent >= 0 ? blockIndent + increment : increment;
    skipBlockScalarIndent(cursor, indent, block);
    return [chomping, indent];
}

/** The chomping a `+` or a `-` asks for, at it. */
function scanChomping(cursor: Cursor): Chomping {
    const chomping = cursor.input.peek() === '+' ? 'keep' : 'strip';
    cursor.skipNonBlank();
    return chomping;
}

/** The indentation a digit gives, at it: a block scalar is indented by one space at least. */
function scanIndentationIndicator(cursor: Cursor, start: Marker): number {
    if (cursor.input.peek() === '0') {
        throw new ScanError(
            start,
            'while scanning a block scalar, found an indentation indicator equal to 0',
        );
    }
    const increment = Number(cursor.input.peek());
    cursor.skipNonBlank();
    return increment;
}

/**
 * The text of a block scalar with no content line. The line break that ends the header is no
 * content, so there is nothing to strip or clip. Kept, the breaks after the header stay, and a
 * last line of white space alone is a line.
 */
function keptOfEmptyBlockScalar(
    cursor: Cursor,
    start: Marker,
    chomping: Chomping,
    trailingBreaks: string,
): string {
    if (chomping !== 'keep') {
        return '';
    }
    const blank = trailingBreaks === '' && cursor.mark.line > start.line;
    return blank && cursor.mark.col > 0 ? '\n' : trailingBreaks;
}

/**
 * Reads a content line of a block scalar from its first content character, with the line break
 * that ends it and the indentation and empty lines after that.
 */
function scanBlockScalarLine(
    cursor: Cursor,
    literal: boolean,
    indent: number,
    block: BlockText,
): void {
    const input = cursor.input;
    const trailingBlank = input.nextIsBlank();
    if (!literal && block.leadingBreak !== '' && !block.leadingBlank && !trailingBlank) {
        block.text += block.trailingBreaks;
        if (block.trailingBreaks === '') {
            block.text += ' ';
        }
    } else {
        block.text += block.leadingBreak + block.trailingBreaks;
    }
    block.trailingBreaks = '';
    block.leadingBlank = trailingBlank;
    while (isYamlNonBreak(input.peek())) {
        block.text += input.peek();
        cursor.skipBlank();
    }
    // The end of the text ends the content line as a line break would, and the scalar with it.
    block.leadingBreak = '\n';
    if (!input.nextIsBreak()) {
        return;
    }
    cursor.skipBreak();
    skipBlockScalarIndent(cursor, indent, block);
    // A last line holding the whole indentation and ended by the end of the text is an empty
    // line.
    if (input.nextIsZ() && cursor.mark.col >= Math.max(indent, 1)) {
        block.trailingBreaks += '\n';
    }
}

/** Skips a block scalar's indentation and its empty lines. */
function skipBlockScalarIndent(
    cursor: Cursor,
    indent: number,
    block: { trailingBreaks: string },
): void {
    for (;;) {
        // Tabs are no indentation.
        while (cursor.mark.col < indent && cursor.input.peek() === ' ') {
            cursor.skipBlank();
        }
        if (!cursor.input.nextIsBreak()) {
            return;
        }
        cursor.skipBreak();
        block.trailingBreaks += '\n';
    }
}

/**
 * The indentation of a block scalar, from its first lines: the longest of the lines of white
 * space before its first content, and at least one more than the block it is in.
 */
function skipBlockScalarFirstLineIndent(
    cursor: Cursor,
    blockIndent: number,
    block: { trailingBreaks: string },
): number {
    let most = 0;
    for (;;) {
        while (cursor.input.peek() === ' ') {
            cursor.skipBlank();
        }
        most = Math.max(most, cursor.mark.col);
        if (!cursor.input.nextIsBreak()) {
            break;
        }
        cursor.skipBreak();
        block.trailingBreaks += '\n';
    }
    // At the top of a text, `|` and a first line that is not indented is indented 0.
    const indent = Math.max(most, blockIndent + 1);
    return blockIndent > 0 ? Math.max(indent, 1) : indent;
}

/**
 * A quoted or a plain scalar's text so far, and the white space read past it and not yet folded
 * into it: the blanks on its line, the line break after its text, and the line breaks after that.
 */
interface Folding {
    text: string;
    whitespaces: string;
    leadingBreak: string;
    trailingBreaks: string;
}

/**
 * Folds the white space before a quoted or a plain scalar's next characters into its text. On one
 * line it is kept; across lines, a single line break is a space and of several all but the first
 * are kept.
 */
function fold(folding: Folding, broken: boolean): void {
    if (!broken) {
        folding.text += folding.whitespaces;
        folding.whitespaces = '';
    } else {
        if (folding.leadingBreak === '') {
            folding.text += folding.trailingBreaks;
        } else {
            folding.text += folding.trailingBreaks === '' ? ' ' : folding.trailingBreaks;
        }
        folding.trailingBreaks = '';
        folding.leadingBreak = '';
    }
}

/**
 * Skips a line break in a quoted or a plain scalar's white space. The first after its text is
 * folded, and the blanks before it are dropped; the others are kept. A line is broken after it.
 */
function skipScalarBreak(cursor: Cursor, folding: Folding, broken: boolean): true {
    cursor.skipBreak();
    if (broken) {
        folding.trailingBreaks += '\n';
    } else {
        folding.whitespaces = '';
        folding.leadingBreak += '\n';
    }
    return true;
}

/**
 * A single- or double-quoted scalar, in a flow collection where `inFlow` says so, and in a block
 * whose indentation is `blockIndent`.
 */
export function scanFlowScalar(
    cursor: Cursor,
    single: boolean,
    inFlow: boolean,
    blockIndent: number,
): Token {
    const start = cursor.mark;
    const folding: Folding = { text: '', whitespaces: '', leadingBreak: '', trailingBreaks: '' };
    const input = cursor.input;
    // The left quote.
    cursor.skipNonBlank();
    for (;;) {
        if (cursor.mark.col === 0 && input.nextIsDocumentIndicator()) {
            throw new ScanError(
                start,
                'while scanning a quoted scalar, found unexpected document indicator',
            );
        }
        if (input.nextIsZ()) {
            throw new ScanError(
                start,
                'while scanning a quoted scalar, found unexpected end of stream',
            );
        }
        if (cursor.mark.col < blockIndent) {
            throw new ScanError(start, 'invalid indentation in quoted scalar');
        }
        const [taken, escapedBreak] = consumeFlowScalarNonWhitespaceChars(cursor, single, start);
        folding.text += taken;
        if ((input.peek() === "'" && single) || (input.peek() === '"' && !single)) {
            break;
        }
        // The white space is kept, or the line breaks folded.
        fold(folding, skipFlowScalarBlanks(cursor, folding, escapedBreak, blockIndent));
    }
    skipFlowScalarEnd(cursor, start, inFlow);
    return {
        span: { start, end: cursor.mark },
        type: { kind: 'Scalar', style: single ? 'single' : 'double', text: folding.text },
    };
}

/**
 * Skips the white space inside a quoted scalar, where `leadingBlanks` says whether an escaped line
 * break has broken its line already, and says whether a line is broken after it.
 */
function skipFlowScalarBlanks(
    cursor: Cursor,
    folding: Folding,
    leadingBlanks: boolean,
    blockIndent: number,
): boolean {
    const input = cursor.input;
    while (input.nextIsBlankOrBreak()) {
        if (!input.nextIsBlank()) {
            leadingBlanks = skipScalarBreak(cursor, folding, leadingBlanks);
        } else {
            if (!leadingBlanks) {
                folding.whitespaces += input.peek();
            } else if (input.peek() === '\t' && cursor.mark.col < blockIndent) {
                throw new ScanError(cursor.mark, 'tab cannot be used as indentation');
            }
            cursor.skipBlank();
        }
    }
    return leadingBlanks;
}

/** Skips the right quote, and refuses anything after it on its line that may not follow a scalar. */
function skipFlowScalarEnd(cursor: Cursor, start: Marker, inFlow: boolean): void {
    cursor.skipNonBlank();
    cursor.skipWsToEol('yes');
    const next = cursor.input.peek();
    const followed =
        ((next === ',' || next === '}' || next === ']') && inFlow) ||
        isBreakz(next) ||
        (next === ':' && (inFlow || start.line === cursor.mark.line));
    if (!followed) {
        throw new ScanError(cursor.mark, 'invalid trailing content after double-quoted scalar');
    }
}

/**
 * The characters of a quoted scalar up to white space, its end or its closing quote, escapes
 * read. The flag is whether an escaped line break ended them.
 */
function consumeFlowScalarNonWhitespaceChars(
    cursor: Cursor,
    single: boolean,
    start: Marker,
): [string, boolean] {
    let text = '';
    const input = cursor.input;
    while (!isBlankOrBreakz(input.peek())) {
        const c = input.peek();
        if (c === "'" && single && input.peekNth(1) === "'") {
            text += "'";
            cursor.skipNNonBlank(2);
        } else if ((c === "'" && single) || (c === '"' && !single)) {
            break;
        } else if (c === '\\' && !single && isBreak(input.peekNth(1))) {
            cursor.skipNonBlank();
            cursor.skipLinebreak();
            return [text, true];
        } else if (c === '\\' && !single) {
            text += resolveFlowScalarEscapeSequence(cursor, start);
        } else {
            text += c;
            cursor.skipNonBlank();
        }
    }
    return [text, false];
}

/** The character an escape of a double-quoted scalar stands for, at its `\`. */
function resolveFlowScalarEscapeSequence(cursor: Cursor, start: Marker): string {
    const named = ESCAPES[cursor.input.peekNth(1)];
    const length = HEX_ESCAPES[cursor.input.peekNth(1)] ?? 0;
    if (named === undefined && length === 0) {
        throw new ScanError(start, 'while parsing a quoted scalar, found unknown escape character');
    }
    cursor.skipNNonBlank(2);
    if (named !== undefined) {
        return named;
    }
    let value = 0;
    for (let at = 0; at < length; at++) {
        const c = cursor.input.peekNth(at);
        if (!isHex(c)) {
            throw new ScanError(
                start,
                'while parsing a quoted scalar, did not find expected hexadecimal number',
            );
        }
        value = value * 16 + asHex(c);
    }
    if (value > 0x10ffff || (value >= 0xd800 && value <= 0xdfff)) {
        throw new ScanError(
            start,
            'while parsing a quoted scalar, found invalid Unicode character escape code',
        );
    }
    cursor.skipNNonBlank(length);
    return String.fromCodePoint(value);
}

/** A plain scalar's token, and where a comment cut it off, where one did. */
interface Plain {
    readonly token: Token;
    readonly interrupted: Marker | undefined;
}

/**
 * A plain scalar, which may go on over several lines where it is indented to `indent` at least.
 * In a flow collection, a flow indicator ends it.
 */
export function scanPlainScalar(cursor: Cursor, indent: number, inFlow: boolean): Plain {
    const start = cursor.mark;
    if (inFlow && start.col < indent) {
        throw new ScanError(start, 'invalid indentation in flow construct');
    }
    const folding: Folding = { text: '', whitespaces: '', leadingBreak: '', trailingBreaks: '' };
    let end = cursor.mark;
    let interrupted: Marker | undefined;
    const input = cursor.input;
    for (;;) {
        if ((cursor.mark.col === 0 && input.nextIsDocumentIndicator()) || input.peek() === '#') {
            interrupted = plainCutByComment(cursor, folding, inFlow);
            break;
        }
        if (scanPlainChars(cursor, folding, inFlow)) {
            end = cursor.mark;
        }
        // The scalar ends at the end of the text, at `: `, or at a flow indicator in a flow.
        if (!input.nextIsBlankOrBreak()) {
            break;
        }
        skipPlainScalarBlanks(cursor, folding, indent, start);
        if (!inFlow && cursor.mark.col < indent) {
            break;
        }
    }
    // A plain scalar takes at least a character: the scanner starts one only at a character
    // that can begin it, and comments, document markers and tabs are passed over before.
    return {
        token: {
            span: { start, end },
            type: { kind: 'Scalar', style: 'plain', text: folding.text },
        },
        interrupted,
    };
}

/**
 * Where a comment cuts a plain scalar off, at a comment or a document marker that ends it. A
 * comment after the scalar and white space, in a block, is refused once a next line would go on
 * with the scalar, which is not known yet.
 */
function plainCutByComment(cursor: Cursor, folding: Folding, inFlow: boolean): Marker | undefined {
    const comment = cursor.input.peek() === '#';
    return comment && folding.text !== '' && folding.whitespaces !== '' && !inFlow
        ? cursor.mark
        : undefined;
}

/**
 * Reads a plain scalar's characters up to white space or what ends it, the white space before them
 * folded, and says whether there were any.
 */
function scanPlainChars(cursor: Cursor, folding: Folding, inFlow: boolean): boolean {
    const input = cursor.input;
    if (inFlow && folding.text === '' && input.peek() === '-' && isFlow(input.peekNth(1))) {
        throw new ScanError(cursor.mark, "plain scalar cannot start with '-' followed by ,[]{}");
    }
    if (input.nextIsBlankOrBreakz() || !input.nextCanBePlainScalar(inFlow)) {
        return false;
    }
    fold(folding, cursor.leadingWhitespace);
    do {
        folding.text += input.peek();
        cursor.skipNonBlank();
    } while (!input.nextIsBlankOrBreakz() && input.nextCanBePlainScalar(inFlow));
    return true;
}

/** Skips the white space inside a plain scalar, indented to `indent` at least. */
function skipPlainScalarBlanks(
    cursor: Cursor,
    folding: Folding,
    indent: number,
    start: Marker,
): void {
    const input = cursor.input;
    while (input.nextIsBlankOrBreak()) {
        if (!input.nextIsBlank()) {
            skipScalarBreak(cursor, folding, cursor.leadingWhitespace);
        } else if (!cursor.leadingWhitespace) {
            folding.whitespaces += input.peek();
            cursor.skipBlank();
        } else if (cursor.mark.col < indent && input.peek() === '\t') {
            // A tab in the indentation is allowed only on a line with nothing else.
            cursor.skipWsToEol('yes');
            if (!input.nextIsBreakz()) {
                throw new ScanError(start, 'while scanning a plain scalar, found a tab');
            }
        } else {
            cursor.skipBlank();
        }
    }
}

/** What an escape of one character after `\` stands for. */
const ESCAPES: Readonly<Record<string, string>> = {
    '0': '\0',
    a: '\x07',
    b: '\x08',
    t: '\t',
    '\t': '\t',
    n: '\n',
    v: '\x0b',
    f: '\x0c',
    r: '\r',
    e: '\x1b',
    ' ': ' ',
    '"': '"',
    '/': '/',
    '\\': '\\',
    N: '\x85',
    _: '\xa0',
    L: '\u2028',
    P: '\u2029',
};

/** How many hexadecimal digits follow each escape of a code. */
const HEX_ESCAPES: Readonly<Record<string, number>> = { x: 2, u: 4, U: 8 };
