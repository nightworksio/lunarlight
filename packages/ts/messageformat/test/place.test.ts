// The line an error is on, as the Rust crate counts it: a message's lines end at `\n`, `\r\n` and a
// lone `\r`, and a `Plural-Forms` header's at `\n` and `\r\n` alone, as gettext splits it.
import { lineAt } from '@nightworksio/lunarlight-shared';
import { Place } from '@nightworksio/lunarlight-lines';
import { expect, test } from 'vitest';

import { Formatter, Message, PluralForms, Unreadable } from '../src/index.ts';
import { Starts } from '../src/place.ts';

const bytes = (text: string): Uint8Array => new TextEncoder().encode(text);

/** The errors of a text that cannot be read: each its kind, its line and its bytes. */
function placed(read: () => unknown): unknown[] {
    try {
        read();
    } catch (error) {
        if (error instanceof Unreadable) {
            return error.errors.map(({ kind, place, end }) => [
                kind,
                place.line,
                place.offset,
                end,
            ]);
        }
        throw error;
    }
    throw new Error('the text was read');
}

test('each byte is on the line the one count of a line puts it on', () => {
    const text = bytes('a\r\nb\rc\n\nd\r\r\ne\n');
    const starts = Starts.of(text);
    for (let at = 0; at <= text.length + 2; at++) {
        expect([at, starts.place(at).line]).toEqual([at, lineAt(text, at)]);
    }
    expect(Starts.NONE.place(9)).toEqual(new Place(9, 1));
});

test('an error is on the line of its first byte', () => {
    expect(placed(() => Message.parse('{a}\r\n{b}\r{c}\n{', 'mf1'))).toEqual([
        ['syntax_error', 4, 14, 14],
    ]);
    expect(placed(() => Message.parse('.local $a = {1}\n.local $a = {2}\n{{x}}'))).toEqual([
        ['duplicate_declaration', 2, 16, 31],
    ]);
    const written = new Formatter('en').format(Message.parse('x\n{$a}'), {});
    expect(written.errors().map(({ kind, place, end }) => [kind, place, end])).toEqual([
        ['unresolved_variable', new Place(2, 2), 6],
    ]);
    expect(written.errors()[0]?.message).toBe('line 2: there is no value for the variable');
});

test('a header is on the lines gettext splits it into, where a lone \r ends none', () => {
    expect(placed(() => PluralForms.fromHeader('Plural-Forms: plural=n;\rnplurals=0'))).toEqual([
        ['unknown_field', 1, 23, 32],
    ]);
    expect(
        placed(() => PluralForms.fromHeader('A: b\r\nPlural-Forms: nplurals=1; plural=n n;')),
    ).toEqual([['syntax_error', 2, 41, 42]]);
});
