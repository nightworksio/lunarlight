// The directives, the tags and the anchors of YAML, each read as one token.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

import { utf8 } from '@nightworksio/lunarlight-bytes';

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
        while (input.nextIsBlank()) {
            cursor.moved(input.skipWhileBlank());
            if (!isBlankOrBreakz(input.peek())) {
                cursor.moved(input.fetchWhileIsYamlNonSpace()[1]);
            }
        }
        token = { span: { start, end: cursor.mark }, type: { kind: 'ReservedDirective' } };
    }
    cursor.skipWsToEol('yes');
    if (!cursor.input.nextIsBreakz()) {
        throw new ScanError(
            start,
            'while scanning a directive, did not find expected comment or line break',
        );
    }
    cursor.skipLinebreak();
    return token;
}

function scanVersionDirectiveValue(cursor: Cursor, mark: Marker): Token {
    cursor.moved(cursor.input.skipWhileBlank());
    scanVersionDirectiveNumber(cursor, mark);
    if (cursor.input.peek() !== '.') {
        throw new ScanError(
            mark,
            "while scanning a YAML directive, did not find expected digit or '.' character",
        );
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
        throw new ScanError(
            start,
            'while scanning a directive, could not find expected directive name',
        );
    }
    if (!isBlankOrBreakz(cursor.input.peek())) {
        throw new ScanError(
            start,
            'while scanning a directive, found unexpected non-alphabetical character',
        );
    }
    return name;
}

function scanVersionDirectiveNumber(cursor: Cursor, mark: Marker): void {
    let length = 0;
    while (isDigit(cursor.input.peek())) {
        if (length + 1 > 9) {
            throw new ScanError(
                mark,
                'while scanning a YAML directive, found extremely long version number',
            );
        }
        length++;
        cursor.skipNonBlank();
    }
    if (length === 0) {
        throw new ScanError(
            mark,
            'while scanning a YAML directive, did not find expected version number',
        );
    }
}

function scanTagDirectiveValue(cursor: Cursor, mark: Marker): Token {
    cursor.moved(cursor.input.skipWhileBlank());
    const handle = scanTagHandle(cursor, true, mark);
    cursor.moved(cursor.input.skipWhileBlank());
    const prefix = scanTagPrefix(cursor, mark);
    if (!cursor.input.nextIsBlankOrBreakz()) {
        throw new ScanError(
            mark,
            'while scanning TAG, did not find expected whitespace or line break',
        );
    }
    return {
        span: { start: mark, end: cursor.mark },
        type: { kind: 'TagDirective', handle, prefix },
    };
}

export function scanTag(cursor: Cursor, inFlow: boolean): Token {
    const start = cursor.mark;
    let handle = '';
    let suffix: string;
    if (cursor.input.peekNth(1) === '<') {
        suffix = scanVerbatimTag(cursor, start);
    } else {
        // The tag is `!suffix` or `!handle!suffix`.
        handle = scanTagHandle(cursor, false, start);
        if (handle.length >= 2 && handle.startsWith('!') && handle.endsWith('!')) {
            suffix = scanTagShorthandSuffix(cursor, '', start);
        } else {
            suffix = scanTagShorthandSuffix(cursor, handle, start);
            handle = '!';
            // The tag `!` alone is the handle `` and the suffix `!`.
            if (suffix === '') {
                handle = '';
                suffix = '!';
            }
        }
    }
    if (isBlankOrBreakz(cursor.input.peek()) || (inFlow && cursor.input.nextIsFlow())) {
        return {
            span: { start, end: cursor.mark },
            type: { kind: 'Tag', handle, suffix },
        };
    }
    throw new ScanError(
        start,
        'while scanning a tag, did not find expected whitespace or line break',
    );
}

function scanTagHandle(cursor: Cursor, directive: boolean, mark: Marker): string {
    if (cursor.input.peek() !== '!') {
        throw new ScanError(mark, "while scanning a tag, did not find expected '!'");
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
        throw new ScanError(mark, "while parsing a tag directive, did not find expected '!'");
    }
    return handle;
}

/** A tag prefix: local, `!` and URI characters, or global, a tag character and URI ones. */
function scanTagPrefix(cursor: Cursor, start: Marker): string {
    let prefix = '';
    const input = cursor.input;
    if (input.peek() === '!') {
        prefix += '!';
        cursor.skipNonBlank();
    } else if (!isTagChar(input.peek())) {
        throw new ScanError(start, 'invalid global tag character');
    } else if (input.peek() === '%') {
        prefix += scanUriEscapes(cursor, start);
    } else {
        prefix += input.peek();
        cursor.skipNonBlank();
    }
    while (isUriChar(input.peek())) {
        if (input.peek() === '%') {
            prefix += scanUriEscapes(cursor, start);
        } else {
            prefix += input.peek();
            cursor.skipNonBlank();
        }
    }
    return prefix;
}

function scanVerbatimTag(cursor: Cursor, start: Marker): string {
    // `!<`
    cursor.skipNonBlank();
    cursor.skipNonBlank();
    let tag = '';
    const input = cursor.input;
    while (isUriChar(input.peek())) {
        if (input.peek() === '%') {
            tag += scanUriEscapes(cursor, start);
        } else {
            tag += input.peek();
            cursor.skipNonBlank();
        }
    }
    if (input.peek() !== '>') {
        throw new ScanError(start, "while scanning a verbatim tag, did not find the expected '>'");
    }
    cursor.skipNonBlank();
    return tag;
}

function scanTagShorthandSuffix(cursor: Cursor, head: string, mark: Marker): string {
    // The head's bytes count, and its `!` is not copied.
    let length = utf8(head).length;
    let suffix = length > 1 ? head.slice(1) : '';
    const input = cursor.input;
    while (isTagChar(input.peek())) {
        if (input.peek() === '%') {
            suffix += scanUriEscapes(cursor, mark);
        } else {
            suffix += input.peek();
            cursor.skipNonBlank();
        }
        length++;
    }
    if (length === 0) {
        throw new ScanError(mark, 'while parsing a tag, did not find expected tag URI');
    }
    return suffix;
}

/** The byte the `%` escape at the cursor writes. */
function escapedByte(cursor: Cursor, mark: Marker): number {
    const input = cursor.input;
    const c = input.peekNth(1);
    const nc = input.peekNth(2);
    if (!(input.peek() === '%' && isHex(c) && isHex(nc))) {
        throw new ScanError(mark, 'while parsing a tag, found an invalid escape sequence');
    }
    return asHex(c) * 16 + asHex(nc);
}

/** How many bytes the UTF-8 character `byte` leads is: none, where it leads none. */
function leadWidth(byte: number): number {
    if ((byte & 0x80) === 0) {
        return 1;
    }
    if ((byte & 0xe0) === 0xc0) {
        return 2;
    }
    if ((byte & 0xf0) === 0xe0) {
        return 3;
    }
    return (byte & 0xf8) === 0xf0 ? 4 : 0;
}

/** One character written as the `%` escapes of its UTF-8. */
function scanUriEscapes(cursor: Cursor, mark: Marker): string {
    let width = 0;
    let code = 0;
    do {
        const byte = escapedByte(cursor, mark);
        if (width === 0) {
            width = leadWidth(byte);
            if (width === 0) {
                throw new ScanError(
                    mark,
                    'while parsing a tag, found an incorrect leading UTF-8 byte',
                );
            }
            code = byte;
        } else {
            if ((byte & 0xc0) !== 0x80) {
                throw new ScanError(
                    mark,
                    'while parsing a tag, found an incorrect trailing UTF-8 byte',
                );
            }
            // The bytes are put side by side, as the parser does, not decoded.
            code = code * 256 + byte;
        }
        cursor.skipNNonBlank(3);
        width--;
    } while (width > 0);
    if (code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) {
        throw new ScanError(mark, 'while parsing a tag, found an invalid UTF-8 codepoint');
    }
    return String.fromCodePoint(code);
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
        throw new ScanError(
            start,
            'while scanning an anchor or alias, did not find expected alphabetic or numeric character',
        );
    }
    return {
        span: { start, end: cursor.mark },
        type: alias ? { kind: 'Alias', name } : { kind: 'Anchor', name },
    };
}
