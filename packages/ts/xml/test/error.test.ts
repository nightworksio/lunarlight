// Why a page is read no further: by its kind, at the byte and on the line it is at, with the
// depth it passed, and holding nothing of the page.
import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { HtmlReader, KINDS, XmlError, kindSays } from '../src/index.ts';

test('a refusal says its kind on the line it is at', () => {
    const deep = new XmlError('too_deep', utf8('a\r\nb\rc'), 5, 64);
    expect([deep.name, deep.kind, deep.at, deep.line, deep.limit]).toEqual([
        'XmlError',
        'too_deep',
        5,
        2,
        64,
    ]);
    expect(deep.message).toBe('line 2: elements are nested deeper than 64');
    expect(JSON.parse(JSON.stringify(deep.said))).toEqual({
        id: 'lines.on_line',
        arguments: { line: 2, fault: { id: 'xml.kind.too_deep', arguments: { limit: 64 } } },
    });
    const syntax = new XmlError('syntax', utf8('\n<a'), 1);
    expect([syntax.message, syntax.limit]).toEqual([
        'line 2: the markup is not written as XML writes it',
        0,
    ]);
    expect(JSON.parse(JSON.stringify(syntax.said))).toEqual({
        id: 'lines.on_line',
        arguments: { line: 2, fault: { id: 'xml.kind.syntax', arguments: {} } },
    });
});

test('each kind says what the Rust crate says, of the limit it passed', () => {
    expect(KINDS).toEqual(['syntax', 'too_deep']);
    expect(kindSays('too_deep', 3)).toBe('elements are nested deeper than 3');
    expect(kindSays('too_deep')).toBe('elements are nested deeper than 0');
    expect(kindSays('syntax', 3)).toBe('the markup is not written as XML writes it');
});

test('a refusal holds nothing of the page', () => {
    const page = utf8('<a title="key-123"');
    let thrown: unknown;
    try {
        new HtmlReader(page, 128).next();
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toBeInstanceOf(XmlError);
    expect(String(thrown)).toBe('XmlError: line 1: the markup is not written as XML writes it');
    expect(inspect(thrown)).not.toContain('key-123');
});
