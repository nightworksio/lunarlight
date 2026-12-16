import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Variables } from '../src/index.ts';
import { isName, queryParameter, referred, substituted } from '../src/variables.ts';

function variables(pairs: readonly (readonly [string, string])[]): Variables {
    let defined = new Variables();
    for (const [name, value] of pairs) {
        const more = defined.with(name, value);
        if (more === undefined) {
            throw new Error(`${name} is no variable`);
        }
        defined = more;
    }
    return defined;
}

test('a variable is named in letters, digits, dash and underscore', () => {
    expect(isName('a-B_9')).toBe(true);
    expect(isName('Zz09')).toBe(true);
    for (const refused of ['', 'a b', 'a.b', 'é', '{$a}', 'a\n', '\na']) {
        expect(isName(refused), refused).toBe(false);
    }
});

test('a variable is defined once with a value a quoted string can hold', () => {
    const defined = variables([
        ['b', '2'],
        ['a', ''],
    ]);
    expect(defined.get('a')).toBe('');
    expect(defined.get('b')).toBe('2');
    expect(defined.get('B')).toBeUndefined();
    expect([...defined]).toEqual([
        ['b', '2'],
        ['a', ''],
    ]);
    expect(defined.size).toBe(2);
    expect(new Variables().size).toBe(0);
    for (const [name, value] of [
        ['a', 'x'],
        ['c d', 'x'],
        ['c', '"'],
        ['c', '\n'],
        ['c', '\r'],
    ] as const) {
        expect(defined.with(name, value), `${name} ${value}`).toBeUndefined();
    }
    expect([...defined]).toHaveLength(2);
});

test('variables never show their values', () => {
    const defined = variables([['token', 'hush']]);
    expect(inspect(defined)).toBe('Variables { size: 1 }');
    expect(JSON.stringify(defined)).toBe('{"size":1}');
});

test('a reference is a name between braces, and anything else is text', () => {
    expect(referred('a{$b}c')).toBe(true);
    expect(referred('{$}{$a b}{$-_9}')).toBe(true);
    for (const text of ['{$a', '$a}', '', '{$}', '{$a b}', '{a}']) {
        expect(referred(text), text).toBe(false);
    }
});

test('each reference is replaced once, and its value never read again', () => {
    const defined = variables([
        ['a', '{$b}'],
        ['b', '2'],
    ]);
    const budget = { left: 100 };
    expect(substituted('x{$a}y{$b}{$c', defined, budget)).toEqual({ text: 'x{$b}y2{$c' });
    expect(budget.left).toBe(95);
    expect(substituted('plain', defined, budget)).toEqual({ text: 'plain' });
    expect(substituted('{${$a}', defined, budget)).toEqual({ text: '{${$b}' });
});

test('a reference to a variable not defined is refused at its byte', () => {
    const defined = variables([['a', 'é']]);
    const budget = { left: 100 };
    expect(substituted('{$a}/{$z}', defined, budget)).toEqual({ unreplaced: 5 });
    expect(substituted('é{$a}é{$z}', defined, budget)).toEqual({ unreplaced: 8 });
});

test('what references add is held to the budget', () => {
    const defined = variables([
        ['a', '12é'],
        ['e', ''],
    ]);
    const budget = { left: 8 };
    expect(substituted('{$a}{$a}', defined, budget)).toEqual({ text: '12é12é' });
    expect(budget.left).toBe(0);
    expect(substituted('{$a}', defined, budget)).toEqual({ unreplaced: 'expanded' });
    expect(substituted('{$e}', defined, { left: 0 })).toEqual({ text: '' });
});

test('a query parameter is the first of its name with a value, decoded', () => {
    const address = 'https://a.example/p.m3u8?x&%61=1%2F2&a=3&b=+#a=4';
    expect(queryParameter(address, 'a')).toEqual({ value: '1/2' });
    expect(queryParameter(address, 'b')).toEqual({ value: '+' });
    expect(queryParameter(address, 'x')).toBe('missing');
    expect(queryParameter(address, 'c')).toBe('missing');
    expect(queryParameter('https://a.example/p.m3u8', 'a')).toBe('missing');
    expect(queryParameter('https://a/?a=', 'a')).toEqual({ value: '' });
    expect(queryParameter('https://a/?ab&b', 'a')).toBe('missing');
    expect(queryParameter('https://a/?a=b=c', 'a')).toEqual({ value: 'b=c' });
    expect(queryParameter('https://a/?=1&a=2', '')).toEqual({ value: '1' });
});

test('a query parameter a quoted string cannot hold is refused', () => {
    for (const bad of ['%22', '%0A', '%0d', '%FF', '%', '%4', '%4G', '%+1']) {
        expect(queryParameter(`https://a/?a=${bad}`, 'a'), bad).toBe('bad');
    }
    expect(queryParameter('https://a/?%ZZ=1&a=2', 'a')).toEqual({ value: '2' });
});
