// A form's fields, read as the Rust crate's own tests read them.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { FORM_BYTES, FORM_FIELDS, Form, FormError, FormLimits } from '../src/index.ts';

/** Each field of `written`, read within the reader's own limits, as plain pairs. */
function pairs(written: string | Uint8Array): [string, string][] {
    return Form.read(written)
        .fields()
        .map(([name, value]) => [name, value.expose()]);
}

test('a form is read as the URL standard reads one', () => {
    expect(pairs('a=1&b=two+words&c=%2F%2b%25&d')).toEqual([
        ['a', '1'],
        ['b', 'two words'],
        ['c', '/+%'],
        ['d', ''],
    ]);
    // An escaped `+` is a `+`, and only a written one is a space.
    expect(pairs('a%2Bb=c%2bd+e')).toEqual([['a+b', 'c+d e']]);
    // Nothing between two `&` is no field; a field may have an empty name.
    expect(pairs('&&a=1&&=2&')).toEqual([
        ['a', '1'],
        ['', '2'],
    ]);
    // A field is cut at its first `=`.
    expect(pairs('a==b=c')).toEqual([['a', '=b=c']]);
    // A `%` that starts no escape is itself, and no UTF-8 is U+FFFD.
    expect(pairs('a=%zz%4&b=%FF%C3%A9')).toEqual([
        ['a', '%zz%4'],
        ['b', '�é'],
    ]);
    expect(pairs('')).toEqual([]);
    expect(pairs('café=é')).toEqual([['café', 'é']]);
    expect(pairs(new TextEncoder().encode('a=%C3%A9'))).toEqual([['a', 'é']]);
});

test('a field given twice is kept twice and no one value is read of it', () => {
    const form = Form.read('to=a&cc=b&to=c&cc=d');
    expect(form.all('to').map((value) => value.expose())).toEqual(['a', 'c']);
    expect(form.all('TO')).toEqual([]);
    expect(() => form.get('to')).toThrow(new FormError('repeated'));
    expect(form.repeated()).toBe('to');
    // The first written, and not the first that is given again.
    expect(Form.read('a=1&b=2&c=3&c=4&b=5&a=6&a=7').repeated()).toBe('a');
    expect(Form.read('a=1&b=2&b=3').repeated()).toBe('b');
    expect(form.get('bcc')).toBeUndefined();
    const once = Form.read('to=a&cc=b');
    expect(once.repeated()).toBeUndefined();
    expect(once.get('cc')?.expose()).toBe('b');
    expect(new Form().repeated()).toBeUndefined();
    expect(Form.read('a&b').repeated()).toBeUndefined();
    // What it answers is its own: changing it changes nothing held.
    form.fields().pop();
    expect(form.fields()).toHaveLength(4);
});

test('a form past its bounds is refused before it is read further', () => {
    const written = 'a=1&b=2&c=3';
    const exact = new FormLimits().bytes(written.length).fields(3);
    expect(Form.read(written, exact).fields()).toHaveLength(3);
    expect(() => Form.read(written, exact.bytes(10))).toThrow(new FormError('too_long'));
    expect(() => Form.read(written, exact.fields(2))).toThrow(new FormError('too_many'));
    // Its bytes are UTF-8's.
    expect(() => Form.read('é', new FormLimits().bytes(1))).toThrow(new FormError('too_long'));
    expect(Form.read('é', new FormLimits().bytes(2)).fields()).toHaveLength(1);
    // Empty parts are no fields, and count for nothing.
    expect(Form.read('&&&a=1&&&', new FormLimits().fields(1)).fields()).toHaveLength(1);
    expect(Form.read('', new FormLimits(0, 0)).fields()).toEqual([]);
    expect(() => Form.read('a', new FormLimits(1, 0))).toThrow(new FormError('too_many'));
});

test('the limits are a mebibyte and a thousand fields unless set', () => {
    const limits = new FormLimits();
    expect([limits.mostBytes(), limits.mostFields()]).toEqual([1024 * 1024, 1000]);
    expect([FORM_BYTES, FORM_FIELDS]).toEqual([1024 * 1024, 1000]);
    const set = limits.bytes(10).fields(2);
    expect([set.mostBytes(), set.mostFields()]).toEqual([10, 2]);
    expect([limits.mostBytes(), limits.mostFields()]).toEqual([1024 * 1024, 1000]);
    expect(() => new FormLimits(-1)).toThrow(RangeError);
    expect(() => limits.fields(1.5)).toThrow(RangeError);
});

test('a form shows no value', () => {
    const form = Form.read('user=ada&password=hunter2');
    const shown = `${inspect(form, { depth: 10 })} ${JSON.stringify(form)} ${String(form.fields())}`;
    expect(shown).not.toContain('ada');
    expect(shown).not.toContain('hunter2');
});

test('an error says its kind and no field', () => {
    for (const [kind, said] of [
        ['too_long', 'the form is longer than is read'],
        ['too_many', 'the form holds more fields than are read'],
        [
            'repeated',
            'more than one field has the name asked for, so which is meant cannot be told',
        ],
    ] as const) {
        const error = new FormError(kind);
        expect([error.kind, error.message, error.name]).toEqual([kind, said, 'FormError']);
        expect(error).toBeInstanceOf(Error);
    }
});
