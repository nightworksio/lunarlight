// The corners of reading MF2 that the vectors do not ask: what each refusal says, and where space
// and marks of direction may be, as the Rust crate reads them.
import { expect, test } from 'vitest';

import { Message, MessageError, Unreadable } from '../src/index.ts';

/** `ok`, or what each error of `text` says. */
function read(text: string): string | string[] {
    try {
        Message.parse(text);
    } catch (error) {
        if (error instanceof Unreadable) {
            return error.errors.map((each) => (each as MessageError).message);
        }
        throw error;
    }
    return 'ok';
}

test('each refusal says what should be there', () => {
    const refused: [string, string][] = [
        ['{{a}} x', 'line 1: the end of the message should be here'],
        ['.foo', 'line 1: a declaration, or a pattern in {{ and }} should be here'],
        ['.input {1} {{}}', 'line 1: a variable should be here'],
        ['.local$x = {1} {{}}', 'line 1: white space should be here'],
        ['.local x = {1} {{}}', 'line 1: a variable should be here'],
        ['.local $x {1} {{}}', 'line 1: = should be here'],
        ['.local $x = 1 {{}}', 'line 1: an expression in { and } should be here'],
        ['.match {{a}}', 'line 1: white space and a variable should be here'],
        ['.input {$x :string} .match $x{{a}}', 'line 1: white space and a variant should be here'],
        [
            '.input {$x :string} .match $x a|{{x}} * {{y}}',
            'line 1: white space, or a pattern in {{ and }} should be here',
        ],
        ['a}b', String.raw`line 1: a \ before this character, or another character should be here`],
        ['{{a', 'line 1: }} should be here'],
        ['{/b/}', 'line 1: } should be here'],
        ['{#b |x|}', 'line 1: } should be here'],
        ['{1 x}', 'line 1: } should be here'],
        ['{1 :number x}', 'line 1: = should be here'],
        ['{$}', 'line 1: a name should be here'],
        ['{1 :number a=}', 'line 1: a value should be here'],
        ['{|a\u0000b|}', 'line 1: the | after a value should be here'],
        ['{|ab}', 'line 1: the | after a value should be here'],
    ];
    expect(refused.map(([text]) => [text, read(text)])).toEqual(
        refused.map(([text, said]) => [text, [said]]),
    );
});

test('space and marks of direction are where the grammar has them', () => {
    expect(['.local $x = { 1} {{}}', '{:a‎:b}', '  {{a}}', ' ‎ '].map(read)).toEqual([
        'ok',
        'ok',
        'ok',
        'ok',
    ]);
});
