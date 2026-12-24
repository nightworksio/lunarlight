// The extent of a piece of an edited text, and of two side by side: what the text of both says of
// its lines.
import { expect, test } from 'vitest';

import { after, type Extent, Span } from '../src/extent.ts';

const bytes = (text: string): Uint8Array => new TextEncoder().encode(text);

/** What `extent` says: its bytes, its lines, its ends of lines, and how it starts and ends. */
function said(extent: Extent): [number, number, boolean, boolean, boolean, boolean] {
    const { lines, newline, crlf, starts, returns } = extent;
    return [extent.bytes, lines, newline, crlf, starts, returns];
}

test('a piece says how it starts and ends and how its lines end', () => {
    expect(said(new Span(bytes('\na\r')))).toEqual([3, 2, true, false, true, true]);
    expect(said(new Span(bytes('a\r\nb')))).toEqual([4, 1, true, true, false, false]);
    expect(said(new Span(bytes('a\r\nb'), 1, 2))).toEqual([1, 1, false, false, false, true]);
});

test('the two halves of a line end, one in each piece, are one line end', () => {
    const text = bytes('a\r\nb');
    const both = after(new Span(text, 0, 2), new Span(text, 2, 4));
    expect(said(both)).toEqual([4, 1, true, true, false, false]);
});

test('a piece of nothing beside another changes nothing, on either side', () => {
    const text = bytes('a\r\nb');
    const [first, second] = [new Span(text, 0, 2), new Span(text, 2, 4)];
    const nothing = new Span(bytes('x'), 0, 0);
    expect(said(after(after(first, nothing), second))).toEqual([4, 1, true, true, false, false]);
    expect(said(after(first, after(nothing, second)))).toEqual([4, 1, true, true, false, false]);
});

test('a piece ends its lines as its first line that ends with a line feed does', () => {
    const crlf = (text: string): boolean => new Span(bytes(text)).crlf;
    expect([crlf('a\nb\r\n'), crlf('a\r\nb\n'), crlf('a\rb\r\n'), crlf('a\rb\n')]).toEqual([
        false,
        true,
        true,
        false,
    ]);
    const text = bytes('a\nb\r\nc');
    // The line feed of a later `\r\n` that starts a piece is not its first line's.
    expect(after(new Span(text, 0, 4), new Span(text, 4, 6)).crlf).toBe(false);
    expect(after(new Span(text, 0, 1), new Span(text, 1, 6)).crlf).toBe(false);
    expect(after(new Span(text, 2, 3), new Span(text, 3, 6)).crlf).toBe(true);
    const later = bytes('ab\r\nc\n');
    expect(after(new Span(later, 0, 1), new Span(later, 1, 6)).crlf).toBe(true);
    expect(after(new Span(later, 0, 4), new Span(later, 4, 6)).crlf).toBe(true);
});
