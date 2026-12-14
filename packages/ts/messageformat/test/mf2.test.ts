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
        ['{{a}} x', 'the end of the message should be here (at byte 6)'],
        ['.foo', 'a declaration, or a pattern in {{ and }} should be here (at byte 0)'],
        ['.input {1} {{}}', 'a variable should be here (at byte 7)'],
        ['.local$x = {1} {{}}', 'white space should be here (at byte 6)'],
        ['.local x = {1} {{}}', 'a variable should be here (at byte 7)'],
        ['.local $x {1} {{}}', '= should be here (at byte 10)'],
        ['.local $x = 1 {{}}', 'an expression in { and } should be here (at byte 12)'],
        ['.match {{a}}', 'white space and a variable should be here (at byte 7)'],
        [
            '.input {$x :string} .match $x{{a}}',
            'white space and a variant should be here (at byte 29)',
        ],
        [
            '.input {$x :string} .match $x a|{{x}} * {{y}}',
            'white space, or a pattern in {{ and }} should be here (at byte 31)',
        ],
        [
            'a}b',
            String.raw`a \ before this character, or another character should be here (at byte 1)`,
        ],
        ['{{a', '}} should be here (at byte 3)'],
        ['{/b/}', '} should be here (at byte 3)'],
        ['{#b |x|}', '} should be here (at byte 4)'],
        ['{1 x}', '} should be here (at byte 3)'],
        ['{1 :number x}', '= should be here (at byte 12)'],
        ['{$}', 'a name should be here (at byte 2)'],
        ['{1 :number a=}', 'a value should be here (at byte 13)'],
        ['{|a\u0000b|}', 'the | after a value should be here (at byte 3)'],
        ['{|ab}', 'the | after a value should be here (at byte 5)'],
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
