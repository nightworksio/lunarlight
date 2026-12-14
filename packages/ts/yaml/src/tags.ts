// The directives, the tags and the anchors of YAML, each read as one token.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

import type { Cursor } from './cursor.ts';
import {
    asHex,
    isAnchorChar,
    isBlankOrBreakz,
    isDigit,
    isHex,
    isTagChar,
    isUriChar,
} from './input.ts';
import { type Marker, ScanError, type Token } from './tokens.ts';

export function scanDirective(cursor: Cursor): Token {
    const start = cursor.mark;
    cursor.skipNonBlank();
    const name = scanDirectiveName(cursor);
    let token: Token;
    if (name === 'YAML') {
        token = scanVersionDirectiveValue(cursor, start);
    } else if (name === 'TAG') {
        token = scanTagDirectiveValue(cursor, start);
    } else {
        const input = cursor.input;
        // Its parameters, each blanks and what is not one, which may be nothing.
        while (input.nextIsBlank()) {
            cursor.moved(input.skipWhileBlank());
            cursor.moved(input.fetchWhileIsYamlNonSpace()[1]);
        }
        token = { span: { start, end: cursor.mark }, type: { kind: 'ReservedDirective' } };
    }
    cursor.skipWsToEol();
    if (!cursor.input.nextIsBreakz()) {
        // While scanning a directive, did not find expected comment or line break.
        throw new ScanError(start);
    }
    cursor.skipLinebreak();
    return token;
}

function scanVersionDirectiveValue(cursor: Cursor, mark: Marker): Token {
    cursor.moved(cursor.input.skipWhileBlank());
    scanVersionDirectiveNumber(cursor, mark);
    if (cursor.input.peek() !== '.') {
        // While scanning a YAML directive, did not find expected digit or '.' character.
        throw new ScanError(mark);
    }
    cursor.skipNonBlank();
    scanVersionDirectiveNumber(cursor, mark);
    return { span: { start: mark, end: cursor.mark }, type: { kind: 'VersionDirective' } };
}

function scanDirectiveName(cursor: Cursor): string {
    const start = cursor.mark;
    const [name, bytes] = cursor.input.fetchWhileIsYamlNonSpace();
    cursor.moved(bytes);
    if (name === '') {
        // While scanning a directive, could not find expected directive name.
        throw new ScanError(start);
    }
    if (!isBlankOrBreakz(cursor.input.peek())) {
        // While scanning a directive, found unexpected non-alphabetical character.
        throw new ScanError(start);
    }
    return name;
}

function scanVersionDirectiveNumber(cursor: Cursor, mark: Marker): void {
    let length = 0;
    while (isDigit(cursor.input.peek())) {
        if (length + 1 > 9) {
            // While scanning a YAML directive, found extremely long version number.
            throw new ScanError(mark);
        }
        length++;
        cursor.skipNonBlank();
    }
    if (length === 0) {
        // While scanning a YAML directive, did not find expected version number.
        throw new ScanError(mark);
    }
}

function scanTagDirectiveValue(cursor: Cursor, mark: Marker): Token {
    cursor.moved(cursor.input.skipWhileBlank());
    const handle = scanTagHandle(cursor, true, mark);
    cursor.moved(cursor.input.skipWhileBlank());
    scanTagPrefix(cursor, mark);
    if (!cursor.input.nextIsBlankOrBreakz()) {
        // While scanning TAG, did not find expected whitespace or line break.
        throw new ScanError(mark);
    }
    return {
        span: { start: mark, end: cursor.mark },
        type: { kind: 'TagDirective', handle },
    };
}

/**
 * A tag. Only its handle is kept, where a `%TAG` directive must declare it: what it says is read
 * again from the text, so the rest is only checked. Every fault in it is refused where it starts.
 */
export function scanTag(cursor: Cursor, inFlow: boolean): Token {
    const start = cursor.mark;
    let handle = '';
    if (cursor.input.peekNth(1) === '<') {
        scanVerbatimTag(cursor, start);
    } else {
        // The tag is `!suffix`, `!!suffix` or `!name!suffix`, and the letters of `!suffix` are
        // read as a handle until no `!` closes them.
        const written = scanTagHandle(cursor, false, start);
        const suffixed = skipTagChars(cursor, start) > 0;
        if (written.length >= 2 && written.endsWith('!')) {
            if (!suffixed) {
                // While parsing a tag, did not find expected tag URI.
                throw new ScanError(start);
            }
            handle = written;
        }
    }
    if (isBlankOrBreakz(cursor.input.peek()) || (inFlow && cursor.input.nextIsFlow())) {
        return { span: { start, end: cursor.mark }, type: { kind: 'Tag', handle } };
    }
    // While scanning a tag, did not find expected whitespace or line break.
    throw new ScanError(start);
}

function scanTagHandle(cursor: Cursor, directive: boolean, mark: Marker): string {
    if (cursor.input.peek() !== '!') {
        // While scanning a tag, did not find expected '!'.
        throw new ScanError(mark);
    }
    cursor.skipNonBlank();
    const [letters, bytes] = cursor.input.fetchWhileIsAlpha();
    let handle = `!${letters}`;
    cursor.moved(bytes);
    if (cursor.input.peek() === '!') {
        handle += '!';
        cursor.skipNonBlank();
    } else if (directive && handle !== '!') {
        // In a `%TAG` directive a handle is `!`, `!!` or `!name!`.
        // While parsing a tag directive, did not find expected '!'.
        throw new ScanError(mark);
    }
    return handle;
}

/**
 * A tag prefix: local, `!` and URI characters, or global, a tag character and URI ones. Both `!`
 * and a tag character are URI characters, so only the first is looked at apart.
 */
function scanTagPrefix(cursor: Cursor, start: Marker): void {
    const input = cursor.input;
    if (input.peek() !== '!' && !isTagChar(input.peek())) {
        // Invalid global tag character.
        throw new ScanError(start);
    }
    while (isUriChar(input.peek())) {
        skipUriChar(cursor, start);
    }
}

function scanVerbatimTag(cursor: Cursor, start: Marker): void {
    // `!<`
    cursor.skipNNonBlank(2);
    while (isUriChar(cursor.input.peek())) {
        skipUriChar(cursor, start);
    }
    if (cursor.input.peek() !== '>') {
        // While scanning a verbatim tag, did not find the expected '>'.
        throw new ScanError(start);
    }
    cursor.skipNonBlank();
}

/** Skips the characters of a tag's suffix, and says how many there were. */
function skipTagChars(cursor: Cursor, mark: Marker): number {
    let count = 0;
    while (isTagChar(cursor.input.peek())) {
        skipUriChar(cursor, mark);
        count++;
    }
    return count;
}

/** Skips one character of a URI: itself, or the `%` escapes of its UTF-8. */
function skipUriChar(cursor: Cursor, mark: Marker): void {
    if (cursor.input.peek() === '%') {
        skipUriEscapes(cursor, mark);
    } else {
        cursor.skipNonBlank();
    }
}

/** The byte the `%` escape at the cursor writes, which it skips. */
function escapedByte(cursor: Cursor, mark: Marker): number {
    const input = cursor.input;
    const c = input.peekNth(1);
    const nc = input.peekNth(2);
    if (!(input.peek() === '%' && isHex(c) && isHex(nc))) {
        // While parsing a tag, found an invalid escape sequence.
        throw new ScanError(mark);
    }
    cursor.skipNNonBlank(3);
    return asHex(c) * 16 + asHex(nc);
}

/**
 * Skips one character written as the `%` escapes of its UTF-8. The parser puts the bytes side by
 * side rather than decoding them, and refuses what that makes past the last code point or among the
 * surrogates, so only a byte below 0x80, or a lead below 0xD8 of two bytes and a byte that trails
 * it, is a character.
 */
function skipUriEscapes(cursor: Cursor, mark: Marker): void {
    const lead = escapedByte(cursor, mark);
    if (lead < 0x80) {
        return;
    }
    if (lead < 0xc0 || lead >= 0xd8) {
        // While parsing a tag, found an incorrect leading UTF-8 byte, or an invalid code point.
        throw new ScanError(mark);
    }
    const trail = escapedByte(cursor, mark);
    if (trail < 0x80 || trail >= 0xc0) {
        // While parsing a tag, found an incorrect trailing UTF-8 byte.
        throw new ScanError(mark);
    }
}

export function scanAnchor(cursor: Cursor, alias: boolean): Token {
    const start = cursor.mark;
    cursor.skipNonBlank();
    let name = '';
    while (isAnchorChar(cursor.input.peek())) {
        name += cursor.input.peek();
        cursor.skipNonBlank();
    }
    if (name === '') {
        // While scanning an anchor or alias, did not find expected alphabetic or numeric character.
        throw new ScanError(start);
    }
    return {
        span: { start, end: cursor.mark },
        type: alias ? { kind: 'Alias', name } : { kind: 'Anchor', name },
    };
}
