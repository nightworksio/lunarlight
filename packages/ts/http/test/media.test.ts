import { expect, test } from 'vitest';

import {
    FORM_TYPE,
    HTML_TYPE,
    JSON_TYPE,
    MediaType,
    OCTET_STREAM_TYPE,
    PROBLEM_TYPE,
    TEXT_TYPE,
    XML_TYPE,
    mediaTypeOf,
} from '../src/index.ts';

function read(text: string): MediaType {
    const media = MediaType.parse(text);
    if (media === undefined) {
        throw new Error(`${text} was refused`);
    }
    return media;
}

test('a media type is its essence in lower case and its parameters as written', () => {
    const media = read('  Application/VND.Api+JSON ; Charset="UTF-8";version=2  ');
    expect([media.essence(), media.type(), media.subtype(), media.suffix()]).toEqual([
        'application/vnd.api+json',
        'application',
        'vnd.api+json',
        'json',
    ]);
    expect([media.parameter('CHARSET'), media.parameter('version'), media.parameter('x')]).toEqual([
        'UTF-8',
        '2',
        undefined,
    ]);
    expect(media.written()).toBe('application/vnd.api+json; charset=UTF-8; version=2');
    expect(JSON.stringify(media)).toBe('{}');
});

test('JSON and XML are told by their names and their suffixes', () => {
    for (const json of [JSON_TYPE, PROBLEM_TYPE, 'application/ld+json']) {
        expect([read(json).isJson(), read(json).isXml()]).toEqual([true, false]);
    }
    for (const xml of [XML_TYPE, 'text/xml', 'image/svg+xml']) {
        expect([read(xml).isJson(), read(xml).isXml()]).toEqual([false, true]);
    }
    for (const neither of [TEXT_TYPE, HTML_TYPE, FORM_TYPE, OCTET_STREAM_TYPE, 'a/b+']) {
        expect([read(neither).isJson(), read(neither).isXml()]).toEqual([false, false]);
    }
    expect(read('a/b+').suffix()).toBeUndefined();
});

test('a value that is no token is written quoted with its escapes', () => {
    const media = read('multipart/form-data; boundary="a b\\"c\\\\d"; empty=""');
    expect(media.parameter('boundary')).toBe('a b"c\\d');
    expect(media.written()).toBe('multipart/form-data; boundary="a b\\"c\\\\d"; empty=""');
});

test('a text not wholly in the grammar or past a bound is no media type', () => {
    for (const refused of [
        '',
        'text',
        'text/',
        'text/plain; charset',
        'text/plain; charset="utf-8',
        'a/b; c="\u0001"',
    ]) {
        expect(MediaType.parse(refused)).toBeUndefined();
    }
    const name = 'a'.repeat(MediaType.MOST_NAME_BYTES);
    expect(MediaType.parse(`${name}/${name}`)).toBeDefined();
    expect(MediaType.parse(`${name}a/b`)).toBeUndefined();
    expect(MediaType.parse(`a/b; p="${'é'.repeat(510)}"`)).toBeUndefined();
    expect(MediaType.parse(`a/b; p="${'é'.repeat(507)}"`)).toBeDefined();
});

test('a response says what its body is by its content type', () => {
    const typed = (type: string) => ({
        status: 200,
        headers: [['Content-Type', type] as const],
        body: '',
    });
    expect(mediaTypeOf(typed('application/problem+json'))?.isJson()).toBe(true);
    expect(mediaTypeOf(typed('not a type'))).toBeUndefined();
    expect(mediaTypeOf({ status: 200, headers: [], body: '' })).toBeUndefined();
    expect(mediaTypeOf(typed('application/json; charset'))).toBeUndefined();
    expect(mediaTypeOf(typed('application/json; charset'), 'lenient')?.essence()).toBe(
        'application/json',
    );
});

test('what a caller does with the parameters changes nothing the media type writes', () => {
    const media = read('text/plain; charset=utf-8');
    const held = media.parameters();
    expect(Object.isFrozen(held) && held.every((pair) => Object.isFrozen(pair))).toBe(true);
    expect(() => {
        (held as [string, string][])[0]?.splice(1, 1, 'x');
    }).toThrow(TypeError);
    expect(media.written()).toBe('text/plain; charset=utf-8');
    expect(media.parameters()).not.toBe(held);
});

test('a lenient reading takes a parameter no grammar reads', () => {
    const lenient = (text: string) => MediaType.read(text, 'lenient');
    const profiled = 'application/ld+json; Profile=https://www.w3.org/ns/activitystreams';
    expect(MediaType.parse(profiled)).toBeUndefined();
    expect(lenient(profiled)?.parameter('profile')).toBe('https://www.w3.org/ns/activitystreams');
    const spoken = (text: string) => lenient(text)?.written();
    expect(spoken('text/plain; charset')).toBe('text/plain');
    expect(spoken('text/plain; charset ; a=b')).toBe('text/plain; a=b');
    expect(spoken('text/plain; charset =  utf-8 ')).toBe('text/plain; charset=utf-8');
    expect(spoken('text/plain; charset=')).toBe('text/plain; charset=""');
    expect(spoken('*/*;q=0.5 junk')).toBe('*/*; q="0.5 junk"');
    expect(spoken('a/b; c="d"')).toBe('a/b; c=d');
    for (const refused of [
        '',
        'text',
        'text/',
        'text/ plain',
        'té/x',
        'a/b; c=d"e',
        'a/b; c="d',
        'a/b; c="d"e',
        'a/b; =c',
        'a/b; c=é',
        'a/b; c=d\u007f',
        'a/b c',
        `a/b${'; p=v'.repeat(MediaType.MOST_PARAMETERS + 1)}`,
    ]) {
        expect(lenient(refused), refused).toBeUndefined();
    }
});

test('a type is followed by its `/`, and a strict parameter by its `=`', () => {
    expect(MediaType.parse('text;plain')).toBeUndefined();
    expect(MediaType.parse('a/b; c d')).toBeUndefined();
    expect(MediaType.parse('application/+json')?.suffix()).toBe('json');
    expect(MediaType.read('a/b; c=;d=e', 'lenient')?.parameter('d')).toBe('e');
});
