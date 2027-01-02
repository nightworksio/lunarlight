// A form in parts, read as the Rust crate's own tests read it.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    BOUNDARY_BYTES,
    Boundary,
    MULTIPART_BYTES,
    MULTIPART_HEADER_BYTES,
    MULTIPART_NAME_BYTES,
    MULTIPART_PART_BYTES,
    MULTIPART_PARTS,
    MULTIPART_TYPE,
    Multipart,
    MultipartError,
    type MultipartKind,
    MultipartLimits,
    safeName,
} from '../src/index.ts';

/** The line that starts a part of the tests' bodies. */
const OPEN = '--b\r\n';

/** The headers of a field named `a`, and the empty line after them. */
const A = 'Content-Disposition: form-data; name="a"\r\n\r\n';

/** `text` as a boundary, which each the tests write here is. */
function boundary(text: string): Boundary {
    const read = Boundary.read(text);
    if (read === undefined) {
        throw new Error(`no boundary: ${text}`);
    }
    return read;
}

const B = boundary('b');

const bytes = (text: string) => new TextEncoder().encode(text);

/** A body of one part whose headers are `headers`, each line with its end. */
const one = (headers: string, content = 'v') => `${OPEN}${headers}\r\n${content}\r\n--b--\r\n`;

/** A body of one part whose `Content-Disposition` is `value`. */
const disposed = (value: string) => one(`Content-Disposition: ${value}\r\n`);

/** The kind, the byte and the part `body` is refused with within `limits`. */
function refused(body: string | Uint8Array, limits?: MultipartLimits): unknown[] {
    try {
        Multipart.read(body, B, limits);
    } catch (error) {
        if (error instanceof MultipartError) {
            return [error.kind, error.at, error.part];
        }
        throw error;
    }
    return ['read'];
}

test('the parts of a form are read in order with what each says of itself', () => {
    const file =
        'Content-Disposition: form-data; name="f"; filename="x.txt"\r\n' +
        'Content-Type: text/plain\r\nX-Note:  \t kept\tas it is \t\r\n\r\n';
    const form = Multipart.read(`${OPEN}${A}one\r\n${OPEN}${file}two\r\n--b--\r\n`, B);
    const [field, second] = form.parts();
    if (field === undefined) {
        throw new Error('two parts were written');
    }
    expect([field.name, field.fileName, field.safeName(), field.contentType()]).toEqual([
        'a',
        undefined,
        undefined,
        undefined,
    ]);
    expect([field.content(), field.text(), field.at]).toEqual([bytes('one'), 'one', 5]);
    expect(field.headers()).toEqual([['content-disposition', 'form-data; name="a"']]);
    expect([second?.name, second?.fileName, second?.safeName(), second?.contentType()]).toEqual([
        'f',
        'x.txt',
        'x.txt',
        'text/plain',
    ]);
    expect([second?.text(), second?.at]).toEqual(['two', 59]);
    expect(second?.headers()).toEqual([
        ['content-disposition', 'form-data; name="f"; filename="x.txt"'],
        ['content-type', 'text/plain'],
        ['x-note', 'kept\tas it is'],
    ]);
    expect(form.parts()).toHaveLength(2);
    // What it answers is its own: changing it changes nothing held.
    form.parts().pop();
    field.headers().pop();
    field.content().fill(0);
    expect([form.parts().length, field.headers().length, field.text()]).toEqual([2, 1, 'one']);
});

test('a body that is a view into a longer buffer is read from where it starts', () => {
    const whole = bytes(`junk${OPEN}${A}one\r\n--b--\r\n`);
    const form = Multipart.read(whole.subarray(4), B);
    expect(form.get('a')?.text()).toBe('one');
    expect(form.get('a')?.at).toBe(OPEN.length);
});

test('what is before the first boundary and after the last is passed over', () => {
    const part = `${OPEN}${A}one\r\n--b--`;
    for (const body of [
        part,
        `${part}\r\n`,
        `${part}\r\nan epilogue, with --b in a line\r\n`,
        `a preamble, with --b in a line\r\n${part}`,
        `\r\n${part}`,
        bytes(part),
    ]) {
        const parts = Multipart.read(body, B).parts();
        expect(parts.map((read) => read.text())).toEqual(['one']);
    }
    for (const none of ['--b--', '--b--\r\n', 'before\r\n--b--\r\nafter', '\r\n--b--']) {
        expect(Multipart.read(none, B).parts()).toEqual([]);
    }
    expect(new Multipart().parts()).toEqual([]);
});

test("a part may be empty, and its content is every byte up to the boundary's line", () => {
    const content = (written: string) =>
        Multipart.read(`${OPEN}${A}${written}\r\n--b--`, B).parts()[0]?.text();
    for (const written of ['', '\r\n', 'x--b\r\ny', 'x\n--b\r\ny', 'x\r--b--', '\r\r\n-', '\0ÿ']) {
        expect(content(written)).toBe(written);
    }
    // A part with headers and no content at all: the boundary's line end is the empty line's.
    const bare = Multipart.read(`${OPEN}${A}--b--`, B).parts();
    expect(bare.map((part) => part.content())).toEqual([new Uint8Array()]);
    // Content that is no UTF-8 is bytes, and no text.
    const body = new Uint8Array([...bytes(`${OPEN}${A}`), 0xff, 0xfe, ...bytes('\r\n--b--')]);
    const [part] = Multipart.read(body, B).parts();
    expect([part?.content(), part?.text()]).toEqual([new Uint8Array([0xff, 0xfe]), undefined]);
});

test('a body with no line of its boundary is unopened', () => {
    expect(refused('')).toEqual(['unopened', 0, undefined]);
    expect(refused('nothing')).toEqual(['unopened', 7, undefined]);
    expect(refused('\n--b\r\n')).toEqual(['unopened', 6, undefined]);
    expect(refused('x--b--')).toEqual(['unopened', 6, undefined]);
    expect(refused('--c--')).toEqual(['unopened', 5, undefined]);
    expect(refused('\r\r\n--')).toEqual(['unopened', 5, undefined]);
});

test('a line of the boundary that neither starts a part nor ends the body is refused', () => {
    for (const body of [
        '--b',
        '--b-',
        '--b\n',
        '--b\r',
        '--bX\r\n',
        '--b \r\n',
        '--b\t--',
        '--b--x',
        '--b--\n',
        '--b--\r',
        '--b-- \r\n',
    ]) {
        expect(refused(body), JSON.stringify(body)).toEqual(['delimiter', 0, undefined]);
    }
    const start = `${OPEN}${A}one\r\n`;
    for (const end of ['--b', '--bb--', '--b\n', '--b--x']) {
        expect(refused(`${start}${end}`)).toEqual(['delimiter', start.length, undefined]);
    }
    expect(refused('before\r\n--bX')).toEqual(['delimiter', 8, undefined]);
    expect(refused('x\r\n--b')).toEqual(['delimiter', 3, undefined]);
});

test('a line of the boundary after the one that ends the body is refused', () => {
    expect(refused('--b--\r\n--b\r\n')).toEqual(['after_close', 7, undefined]);
    expect(refused('--b--\r\nxx\r\n--b--')).toEqual(['after_close', 11, undefined]);
    const closed = `${OPEN}${A}one\r\n--b--`;
    expect(refused(`${closed}\r\n${OPEN}${A}two\r\n--b--`)).toEqual([
        'after_close',
        closed.length + 2,
        undefined,
    ]);
});

test('a body that ends within a part is unclosed', () => {
    const start = `${OPEN}${A}one`;
    for (const end of ['', '\r\n', '\r\n--', '\n--b--', '\r\n-b--']) {
        const body = `${start}${end}`;
        expect(refused(body)).toEqual(['unclosed', body.length, 0]);
    }
    const second = `${OPEN}${A}one\r\n${OPEN}${A}`;
    expect(refused(second)).toEqual(['unclosed', second.length, 1]);
    // Headers that never end are unclosed where the limits read as much.
    const headers = `${OPEN}Content-Disposition: form-data; name="a"\r\n`;
    const left = headers.length - OPEN.length;
    const within = (most: number) => refused(headers, new MultipartLimits().headerBytes(most));
    expect(within(left)).toEqual(['unclosed', headers.length, 0]);
    expect(within(left - 1)).toEqual(['header_too_long', OPEN.length, 0]);
    expect(refused(OPEN)).toEqual(['unclosed', OPEN.length, 0]);
});

test('a body past a bound is refused at the bound', () => {
    const body = `${OPEN}${A}one\r\n${OPEN}${A}three\r\n--b--`;
    const exact = new MultipartLimits(body.length, 2, A.length - 4, 5, 1);
    expect(Multipart.read(body, B, exact).parts()).toHaveLength(2);
    expect(refused(body, exact.bytes(body.length - 1))).toEqual([
        'too_long',
        body.length - 1,
        undefined,
    ]);
    const second = OPEN.length * 2 + A.length + 'one\r\n'.length;
    expect(refused(body, exact.parts(1))).toEqual(['too_many', second, 1]);
    expect(refused(body, exact.parts(0))).toEqual(['too_many', OPEN.length, 0]);
    expect(refused(body, exact.headerBytes(A.length - 5))).toEqual([
        'header_too_long',
        OPEN.length,
        0,
    ]);
    expect(refused(body, exact.partBytes(4))).toEqual(['part_too_long', second + A.length, 1]);
    expect(refused(body, exact.partBytes(2))).toEqual(['part_too_long', OPEN.length + A.length, 0]);
    expect(refused(body, exact.nameBytes(0))).toEqual(['name_too_long', OPEN.length, 0]);
    // No part is no part too many, and its bytes are UTF-8's.
    expect(Multipart.read('--b--', B, new MultipartLimits(5, 0)).parts()).toEqual([]);
    const accented = `${OPEN}${A}é\r\n--b--`;
    expect(refused(accented, new MultipartLimits(accented.length))).toEqual([
        'too_long',
        accented.length,
        undefined,
    ]);
    expect(refused(accented, new MultipartLimits(accented.length + 1))).toEqual(['read']);
    // A name is counted in the bytes of its UTF-8.
    const named = disposed('form-data; name="é"');
    expect(refused(named, new MultipartLimits().nameBytes(2))).toEqual(['read']);
    expect(refused(named, new MultipartLimits().nameBytes(1))).toEqual([
        'name_too_long',
        OPEN.length,
        0,
    ]);
});

test("a line of a part's headers that is no header is refused where it starts", () => {
    const disposition = 'Content-Disposition: form-data; name="a"\r\n';
    for (const line of [
        'no colon',
        ': no name',
        'Bad Name: x',
        ' folded: x',
        'X-A: a\nb',
        'X-A: a\rb',
        'X-A: a\0b',
        'X-A: a\x1fb',
        'X-A: a\x7fb',
        '--b',
    ]) {
        const first = one(`${line}\r\n${disposition}`);
        expect(refused(first), JSON.stringify(line)).toEqual(['header', OPEN.length, 0]);
        const third = one(`${disposition}X-B: b\r\n${line}\r\n`);
        const at = OPEN.length + disposition.length + 'X-B: b\r\n'.length;
        expect(refused(third), JSON.stringify(line)).toEqual(['header', at, 0]);
    }
    // A header that is no UTF-8 is none.
    const body = new Uint8Array([
        ...bytes(`${OPEN}X-A: `),
        0xff,
        ...bytes(`\r\n${disposition}\r\nv\r\n--b--`),
    ]);
    expect(refused(body)).toEqual(['header', OPEN.length, 0]);
    // A tab and a space are no control characters a header refuses, a byte order mark is no part
    // of a name, and a name is read in any case.
    const tabbed = one('CONTENT-disposition:\tform-data;\tname="a"\r\n');
    expect(Multipart.read(tabbed, B).parts()[0]?.name).toBe('a');
    expect(refused(one(`\ufeff${disposition}`))).toEqual(['header', OPEN.length, 0]);
});

test('a part is named by one Content-Disposition of form-data', () => {
    const named = (value: string) => {
        const [part] = Multipart.read(disposed(value), B).parts();
        return [part?.name, part?.fileName];
    };
    expect(named('form-data; name="a"')).toEqual(['a', undefined]);
    expect(named('FORM-Data;NAME=a')).toEqual(['a', undefined]);
    expect(named('form-data ; name=a ; filename=x.txt ')).toEqual(['a', 'x.txt']);
    expect(named('form-data; filename=""; name=""')).toEqual(['', '']);
    expect(named('form-data; name="a"; other="x; name=b"')).toEqual(['a', undefined]);
    expect(named('form-data; name="a"; filename="x"; other=y')).toEqual(['a', 'x']);
    for (const value of [
        'attachment; name="a"',
        'form-datax; name="a"',
        '; name="a"',
        'form-data',
        'form-data; filename="x"',
        'form-data name="a"',
        'form-data; name="a";',
        'form-data; name="a"; ;',
        'form-data; name',
        'form-data; name=',
        'form-data; name="a',
        'form-data; name="a"x',
        'form-data; name="a"; name="b"',
        'form-data; name="a"; NAME="a"',
        'form-data; name="a"; filename="x"; filename="y"',
        'form-data; name="a"; filename*=UTF-8\'\'x',
        'form-data; name="a"; filename*0="x"',
        "form-data; name*=UTF-8''a",
    ]) {
        expect(refused(disposed(value)), value).toEqual(['disposition', OPEN.length, 0]);
    }
    expect(refused(one('Content-Type: text/plain\r\n'))).toEqual(['disposition', OPEN.length, 0]);
    expect(refused(`${OPEN}\r\nv\r\n--b--`)).toEqual(['disposition', OPEN.length, 0]);
    const line = A.slice(0, -4);
    expect(refused(one(`${line}\r\n${line}\r\n`))).toEqual(['disposition', OPEN.length, 0]);
});

test('a quoted name is read as a browser writes one', () => {
    const body = disposed(
        'form-data; name="a%22b%0D%0Ac%22%0D%0A"; filename="C:\\dir\\50%.txt %2F %0a %0d %2 %22"',
    );
    const [part] = Multipart.read(body, B).parts();
    expect(part?.name).toBe('a"b\r\nc"\r\n');
    expect(part?.fileName).toBe('C:\\dir\\50%.txt %2F %0a %0d %2 "');
    // An unquoted name is a token, as it is written.
    expect(Multipart.read(disposed('form-data; name=a%22b'), B).parts()[0]?.name).toBe('a%22b');
});

test("a part's content type is its one Content-Type as written", () => {
    const typed = (headers: string) =>
        Multipart.read(one(`${A.slice(0, -2)}${headers}`), B)
            .parts()[0]
            ?.contentType();
    expect(typed('')).toBeUndefined();
    expect(typed('content-TYPE: Text/Plain; charset=x\r\n')).toBe('Text/Plain; charset=x');
    expect(typed('Content-Type: a/b\r\nContent-Type: c/d\r\n')).toBeUndefined();
    expect(typed('X-A: b\r\nContent-Type: a/b\r\n')).toBe('a/b');
});

test('a name is safe where it can be one segment of a path', () => {
    for (const safe of ['a.txt', '.profile', 'a.', 'a..b', 'résumé (1).pdf', ' ', 'a:b', '%2F']) {
        expect(safeName(safe)).toBe(safe);
    }
    for (const unsafe of [
        '',
        '.',
        '..',
        '...',
        'a/b',
        '/',
        'a\\b',
        '..\\x',
        '../x',
        'a\0b',
        'a\nb',
        'a\tb',
        'a\x7f',
        'a\x85',
    ]) {
        expect(safeName(unsafe), JSON.stringify(unsafe)).toBeUndefined();
    }
    const named = (file: string) => {
        const [part] = Multipart.read(
            disposed(`form-data; name="a"; filename="${file}"`),
            B,
        ).parts();
        return [part?.fileName, part?.safeName()];
    };
    expect(named('../../etc/passwd')).toEqual(['../../etc/passwd', undefined]);
    expect(named('a%0Ab')).toEqual(['a\nb', undefined]);
    expect(named('ok.png')).toEqual(['ok.png', 'ok.png']);
    expect(
        Multipart.read(disposed('form-data; name="a"'), B).parts()[0]?.safeName(),
    ).toBeUndefined();
});

test('a name given twice is kept twice and no one part is read of it', () => {
    const b = A.replace('"a"', '"b"');
    const form = Multipart.read(`${OPEN}${A}1\r\n${OPEN}${b}2\r\n${OPEN}${A}3\r\n--b--`, B);
    expect(form.all('a').map((part) => part.text())).toEqual(['1', '3']);
    expect(form.all('A')).toEqual([]);
    const third = (OPEN.length + A.length + 3) * 2 + OPEN.length;
    expect(() => form.get('a')).toThrow(new MultipartError('repeated', third, 2));
    let thrown: unknown;
    try {
        form.get('a');
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toMatchObject({ kind: 'repeated', at: third, part: 2 });
    expect(form.repeated()).toBe('a');
    expect(form.get('b')?.text()).toBe('2');
    expect(form.get('c')).toBeUndefined();
    const once = Multipart.read(`${OPEN}${A}1\r\n${OPEN}${b}2\r\n--b--`, B);
    expect(once.repeated()).toBeUndefined();
    expect(new Multipart().repeated()).toBeUndefined();
});

test('a boundary is checked as RFC 2046 writes one', () => {
    const longest = 'x'.repeat(BOUNDARY_BYTES);
    for (const boundary of [
        'b',
        'a b',
        "'()+_,-./:=?",
        '----WebKitFormBoundary7MA4YWxk',
        longest,
    ]) {
        expect(Boundary.read(boundary)?.text).toBe(boundary);
    }
    for (const none of ['', 'a ', ' ', 'a"b', 'a*b', 'aé', 'a\r\nb', 'b\n', '\nb', `${longest}x`]) {
        expect(Boundary.read(none), JSON.stringify(none)).toBeUndefined();
    }
});

test("a boundary is the one a form's Content-Type names", () => {
    expect(Boundary.of('multipart/form-data; boundary=b')?.text).toBe('b');
    expect(Boundary.of('Multipart/Form-Data; charset=utf-8; BOUNDARY="a b"')?.text).toBe('a b');
    for (const none of [
        'multipart/form-data',
        'multipart/form-data; charset=utf-8',
        'multipart/mixed; boundary=b',
        'application/x-www-form-urlencoded; boundary=b',
        'multipart/form-data; boundary=b; boundary=b',
        'multipart/form-data; boundary="a*b"',
        'multipart/form-data; boundary=',
        'not a type',
        '',
    ]) {
        expect(Boundary.of(none), none).toBeUndefined();
    }
});

test("the limits are the reader's own unless set, and the crate's", () => {
    const read = (limits: MultipartLimits) => [
        limits.mostBytes(),
        limits.mostParts(),
        limits.mostHeaderBytes(),
        limits.mostPartBytes(),
        limits.mostNameBytes(),
    ];
    const limits = new MultipartLimits();
    expect(read(limits)).toEqual([32 * 1024 * 1024, 1000, 8192, 32 * 1024 * 1024, 256]);
    const table = tables('http')['MULTIPART'] as Readonly<Record<string, unknown>>;
    expect({
        MEDIA: MULTIPART_TYPE,
        MOST_BOUNDARY_BYTES: BOUNDARY_BYTES,
        LIMITS: {
            bytes: MULTIPART_BYTES,
            header_bytes: MULTIPART_HEADER_BYTES,
            name_bytes: MULTIPART_NAME_BYTES,
            part_bytes: MULTIPART_PART_BYTES,
            parts: MULTIPART_PARTS,
        },
    }).toEqual({ ...table, KINDS: undefined });
    const set = new MultipartLimits(2, 3, 4, 5, 6);
    expect(read(set)).toEqual([2, 3, 4, 5, 6]);
    expect(read(set.bytes(7))).toEqual([7, 3, 4, 5, 6]);
    expect(read(set.parts(7))).toEqual([2, 7, 4, 5, 6]);
    expect(read(set.headerBytes(7))).toEqual([2, 3, 7, 5, 6]);
    expect(read(set.partBytes(7))).toEqual([2, 3, 4, 7, 6]);
    expect(read(set.nameBytes(7))).toEqual([2, 3, 4, 5, 7]);
    expect(read(set)).toEqual([2, 3, 4, 5, 6]);
    expect(() => new MultipartLimits(-1)).toThrow(RangeError);
    expect(() => limits.parts(1.5)).toThrow(RangeError);
});

test('a form shows no content', () => {
    const form = Multipart.read(`${OPEN}${A}hunter2\r\n--b--`, B);
    const [part] = form.parts();
    const shown = `${inspect(form, { depth: 10 })} ${inspect(part, { depth: 10 })} ${JSON.stringify(part)}`;
    expect(shown).not.toContain('hunter2');
    expect(shown).not.toContain('104');
});

test("an error says its kind and its place, and its kinds are the crate's", () => {
    const said: Readonly<Record<MultipartKind, string>> = {
        too_long: 'the body is longer than is read',
        unopened: 'no line of the body is its boundary',
        delimiter: 'a line of the boundary neither starts a part nor ends the body',
        after_close: 'a line of the boundary follows the one that ends the body',
        too_many: 'the body holds more parts than are read',
        header_too_long: "a part's headers are longer than are read",
        header: "a line of a part's headers is no header",
        disposition: 'a part has no one Content-Disposition of form-data that names it once',
        name_too_long: "a part's name is longer than is read",
        part_too_long: "a part's content is longer than is read",
        unclosed: 'the body ends before the boundary that ends its last part',
        repeated: 'more than one part has the name asked for, so which is meant cannot be told',
    };
    const table = tables('http')['MULTIPART'] as { readonly KINDS: readonly string[] };
    expect(Object.keys(said)).toEqual(table.KINDS);
    for (const [kind, sentence] of Object.entries(said) as [MultipartKind, string][]) {
        const whole = new MultipartError(kind, 7);
        expect([whole.kind, whole.at, whole.part, whole.name]).toEqual([
            kind,
            7,
            undefined,
            'MultipartError',
        ]);
        expect(whole.message).toBe(`${sentence}, at byte 7 of the body`);
        const within = new MultipartError(kind, 8, 0);
        expect([within.at, within.part]).toEqual([8, 0]);
        expect(within.message).toBe(`${sentence}, at byte 8 of the body, in part 0`);
        expect(whole).toBeInstanceOf(Error);
    }
});
