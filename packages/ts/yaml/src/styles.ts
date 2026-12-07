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

/** A literal or a folded scalar, in a block whose indentation is `blockIndent`. */
export function scanBlockScalar(cursor: Cursor, literal: boolean, blockIndent: number): Token {
    const start = cursor.mark;
    let chomping: Chomping = 'clip';
    let increment = 0;
    let indent = 0;
    let leadingBlank = false;
    const style: ScalarStyle = literal ? 'literal' : 'folded';
    let text = '';
    let leadingBreak = '';
    const trailing = { breaks: '' };
    const input = cursor.input;
    const indicator = (): void => {
        if (input.peek() === '0') {
            throw new ScanError(
                start,
                'while scanning a block scalar, found an indentation indicator equal to 0',
            );
        }
        increment = Number(input.peek());
        cursor.skipNonBlank();
    };

    // `|` or `>`
    cursor.skipNonBlank();
    if (input.peek() === '+' || input.peek() === '-') {
        chomping = input.peek() === '+' ? 'keep' : 'strip';
        cursor.skipNonBlank();
        if (input.nextIsDigit()) {
            indicator();
        }
    } else if (input.nextIsDigit()) {
        indicator();
        if (input.peek() === '+' || input.peek() === '-') {
            chomping = input.peek() === '+' ? 'keep' : 'strip';
            cursor.skipNonBlank();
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
    if (increment > 0) {
        indent = blockIndent >= 0 ? blockIndent + increment : increment;
    }
    // The leading line breaks, and the indentation where no indicator gave it.
    if (indent === 0) {
        indent = skipBlockScalarFirstLineIndent(cursor, blockIndent, trailing);
    } else {
        skipBlockScalarIndent(cursor, indent, trailing);
    }
    // The text ends with no content, as `- |+` does.
    if (input.nextIsZ()) {
        // The line break that ends the header is no content, so with no content line there
        // is nothing to strip or clip. Kept, the breaks after the header stay, and a last
        // line of white space alone is a line.
        const contents =
            chomping !== 'keep'
                ? ''
                : trailing.breaks === '' && cursor.mark.line > start.line && cursor.mark.col > 0
                  ? '\n'
                  : trailing.breaks;
        return {
            span: { start, end: cursor.mark },
            type: { kind: 'Scalar', style, text: contents },
        };
    }
    if (cursor.mark.col < indent && cursor.mark.col > blockIndent) {
        throw new ScanError(cursor.mark, 'wrongly indented line in block scalar');
    }
    while (cursor.mark.col === indent && isYamlNonBreak(input.peek())) {
        // A document marker ends the scalar, whether it starts another document or not.
        if (indent === 0 && input.nextIsDocumentIndicator()) {
            break;
        }
        // At the first content character of a content line.
        const trailingBlank = input.nextIsBlank();
        if (!literal && leadingBreak !== '' && !leadingBlank && !trailingBlank) {
            text += trailing.breaks;
            if (trailing.breaks === '') {
                text += ' ';
            }
        } else {
            text += leadingBreak + trailing.breaks;
        }
        leadingBreak = '';
        trailing.breaks = '';
        leadingBlank = input.nextIsBlank();
        while (isYamlNonBreak(input.peek())) {
            text += input.peek();
            cursor.skipBlank();
        }
        if (!input.nextIsBreak()) {
            // The end of the text ends the content line as a line break would.
            leadingBreak += '\n';
            break;
        }
        cursor.skipBreak();
        leadingBreak += '\n';
        skipBlockScalarIndent(cursor, indent, trailing);
        // A last line holding the whole indentation and ended by the end of the text is an
        // empty line.
        if (input.nextIsZ() && cursor.mark.col >= Math.max(indent, 1)) {
            trailing.breaks += '\n';
        }
    }
    if (chomping !== 'strip') {
        text += leadingBreak;
    }
    if (chomping === 'keep') {
        text += trailing.breaks;
    }
    return { span: { start, end: cursor.mark }, type: { kind: 'Scalar', style, text } };
}

/** Skips a block scalar's indentation and its empty lines. */
function skipBlockScalarIndent(cursor: Cursor, indent: number, trailing: { breaks: string }): void {
    for (;;) {
        // Tabs are no indentation.
        while (cursor.mark.col < indent && cursor.input.peek() === ' ') {
            cursor.skipBlank();
        }
        if (!cursor.input.nextIsBreak()) {
            return;
        }
        cursor.skipBreak();
        trailing.breaks += '\n';
    }
}

/**
 * The indentation of a block scalar, from its first lines: the longest of the lines of white
 * space before its first content, and at least one more than the block it is in.
 */
function skipBlockScalarFirstLineIndent(
    cursor: Cursor,
    blockIndent: number,
    trailing: { breaks: string },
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
        trailing.breaks += '\n';
    }
    // At the top of a text, `|` and a first line that is not indented is indented 0.
    const indent = Math.max(most, blockIndent + 1);
    return blockIndent > 0 ? Math.max(indent, 1) : indent;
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
    let text = '';
    let leadingBreak = '';
    let trailingBreaks = '';
    let whitespaces = '';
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
        text += taken;
        let leadingBlanks = escapedBreak;
        if ((input.peek() === "'" && single) || (input.peek() === '"' && !single)) {
            break;
        }
        while (input.nextIsBlank() || input.nextIsBreak()) {
            if (input.nextIsBlank()) {
                if (leadingBlanks) {
                    if (input.peek() === '\t' && cursor.mark.col < blockIndent) {
                        throw new ScanError(cursor.mark, 'tab cannot be used as indentation');
                    }
                } else {
                    whitespaces += input.peek();
                }
                cursor.skipBlank();
            } else if (leadingBlanks) {
                cursor.skipBreak();
                trailingBreaks += '\n';
            } else {
                whitespaces = '';
                cursor.skipBreak();
                leadingBreak += '\n';
                leadingBlanks = true;
            }
        }
        // The white space is kept, or the line breaks folded.
        if (!leadingBlanks) {
            text += whitespaces;
            whitespaces = '';
        } else if (leadingBreak === '') {
            text += trailingBreaks;
            trailingBreaks = '';
        } else {
            text += trailingBreaks === '' ? ' ' : trailingBreaks;
            trailingBreaks = '';
            leadingBreak = '';
        }
    }
    // The right quote, and nothing after it on its line but what may follow a scalar.
    cursor.skipNonBlank();
    cursor.skipWsToEol('yes');
    const next = input.peek();
    const followed =
        ((next === ',' || next === '}' || next === ']') && inFlow) ||
        isBreakz(next) ||
        (next === ':' && (inFlow || start.line === cursor.mark.line));
    if (!followed) {
        throw new ScanError(cursor.mark, 'invalid trailing content after double-quoted scalar');
    }
    return {
        span: { start, end: cursor.mark },
        type: { kind: 'Scalar', style: single ? 'single' : 'double', text },
    };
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
    let text = '';
    let whitespaces = '';
    let leadingBreak = '';
    let trailingBreaks = '';
    let end = cursor.mark;
    let interrupted: Marker | undefined;
    const input = cursor.input;
    for (;;) {
        if ((cursor.mark.col === 0 && input.nextIsDocumentIndicator()) || input.peek() === '#') {
            // A comment after the scalar and white space, in a block, is refused once a next
            // line would go on with the scalar, which is not known yet.
            if (input.peek() === '#' && text !== '' && whitespaces !== '' && !inFlow) {
                interrupted = cursor.mark;
            }
            break;
        }
        if (inFlow && text === '' && input.peek() === '-' && isFlow(input.peekNth(1))) {
            throw new ScanError(
                cursor.mark,
                "plain scalar cannot start with '-' followed by ,[]{}",
            );
        }
        if (!input.nextIsBlankOrBreakz() && input.nextCanBePlainScalar(inFlow)) {
            if (cursor.leadingWhitespace) {
                if (leadingBreak === '') {
                    text += trailingBreaks;
                } else {
                    text += trailingBreaks === '' ? ' ' : trailingBreaks;
                }
                trailingBreaks = '';
                leadingBreak = '';
                cursor.leadingWhitespace = false;
            } else {
                text += whitespaces;
                whitespaces = '';
            }
            text += input.peek();
            cursor.skipNonBlank();
            while (!input.nextIsBlankOrBreakz() && input.nextCanBePlainScalar(inFlow)) {
                text += input.peek();
                cursor.skipNonBlank();
            }
            end = cursor.mark;
        }
        // The scalar ends at the end of the text, at `: `, or at a flow indicator in a flow.
        if (!(input.nextIsBlank() || input.nextIsBreak())) {
            break;
        }
        while (input.nextIsBlankOrBreak()) {
            if (input.nextIsBlank()) {
                if (!cursor.leadingWhitespace) {
                    whitespaces += input.peek();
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
            } else if (cursor.leadingWhitespace) {
                cursor.skipBreak();
                trailingBreaks += '\n';
            } else {
                whitespaces = '';
                cursor.skipBreak();
                leadingBreak += '\n';
                cursor.leadingWhitespace = true;
            }
        }
        if (!inFlow && cursor.mark.col < indent) {
            break;
        }
    }
    // A plain scalar takes at least a character: the scanner starts one only at a character
    // that can begin it, and comments, document markers and tabs are passed over before.
    return {
        token: { span: { start, end }, type: { kind: 'Scalar', style: 'plain', text } },
        interrupted,
    };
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
