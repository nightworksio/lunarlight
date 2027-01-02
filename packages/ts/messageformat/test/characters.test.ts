// The characters a message is read by, the tags in its text, and what each error says: each edge
// as the Rust crate draws it.
import { Place } from '@nightworksio/lunarlight-lines';
import { expect, test } from 'vitest';

import { inName, startsName, width } from '../src/chars.ts';
import { MessageError, Unevaluable } from '../src/error.ts';
import { type ErrorKind, Message, PluralForms, Unreadable } from '../src/index.ts';

test('a lead byte says how wide its character is, from its first value of each width', () => {
    expect([0x7f, 0xbf, 0xc0, 0xdf, 0xe0, 0xef, 0xf0].map(width)).toEqual([1, 1, 2, 2, 3, 3, 4]);
});

test('a name starts with a letter of ASCII, `+`, `_`, or a character past U+A0 that is no space', () => {
    const starts = [0x2b, 0x5f, 0x41, 0x5a, 0x61, 0x7a, 0xa1, 0x1681, 0x1fff, 0x200b, 0x200d];
    expect(starts.filter((code) => !startsName(code))).toEqual([]);
    expect(
        [0x2027, 0x2030, 0x205e, 0x2060, 0x2065, 0x206a, 0x2fff, 0x3001, 0xfdcf, 0xfdf0].filter(
            (code) => !startsName(code),
        ),
    ).toEqual([]);
    const never = [
        0x2d, 0x30, 0x40, 0x5b, 0x60, 0x7b, 0xa0, 0x61c, 0x1680, 0x2000, 0x2005, 0x200a, 0x200e,
        0x200f, 0x2028, 0x202f, 0x205f, 0x2066, 0x2069, 0x3000, 0xfdd0, 0xfdef, 0xfffe, 0x1ffff,
    ];
    expect(never.filter((code) => startsName(code))).toEqual([]);
    expect([0x30, 0x39, 0x2d, 0x2e].every(inName)).toBe(true);
});

/** The tags of `text` that are not paired, as `check` finds them. */
function unpaired(text: string): string[] {
    return Message.parse(text)
        .check('en')
        .map(({ kind, name }) => `${kind} ${name}`);
}

test('a void tag of HTML is closed by nothing', () => {
    expect(['<br>', '<hr>', '<img src=a>', '<input>', '<wbr>'].map(unpaired)).toEqual([
        [],
        [],
        [],
        [],
        [],
    ]);
    expect(unpaired('<b>')).toEqual(['unpaired_markup b']);
});

test('a tag whose `>` is after a placeholder is found there', () => {
    expect(unpaired('<b {$x}>bold')).toEqual(['unpaired_markup b']);
    expect(unpaired('<b {$x}>bold</b>')).toEqual([]);
});

test('what is within a tag is no tag of its own', () => {
    expect(unpaired('<b <i>')).toEqual(['unpaired_markup b']);
});

test('a name that a `<` follows is no tag of its own', () => {
    expect(unpaired('<b<i>')).toEqual(['unpaired_markup i']);
});

test('a tag’s name starts with a letter', () => {
    expect(unpaired('<1b> <-b>')).toEqual([]);
});

test('an error is the same as another of the same kind, the same expectation and the same place', () => {
    const at = new Place(1, 1);
    const error = new MessageError('syntax_error', at, 2, 'close');
    expect(error.same(new MessageError('syntax_error', at, 2, 'close'))).toBe(true);
    expect(error.same(new MessageError('too_long', at, 2))).toBe(false);
    expect(error.same(new MessageError('syntax_error', at, 2, 'expression'))).toBe(false);
    expect(error.same(new MessageError('syntax_error', new Place(0, 1), 2, 'close'))).toBe(false);
    expect(error.same(new MessageError('syntax_error', at, 3, 'close'))).toBe(false);
});

test('each error of a message says what the crate says', () => {
    const words: Record<Exclude<ErrorKind, 'syntax_error'>, string> = {
        too_long: 'the message is too long',
        too_deep: 'there are over 32 messages within each other',
        variant_key_mismatch: 'the variant does not have one key for each selector',
        missing_fallback_variant: 'no variant is there for every other value',
        missing_selector_annotation: 'nothing says how to choose by this variable',
        duplicate_declaration: 'the variable was declared or used before',
        duplicate_option_name: 'the option is there twice',
        duplicate_variant: 'another variant has the same keys',
        unresolved_variable: 'there is no value for the variable',
        unknown_function: 'there is no such function',
        bad_selector: 'nothing can be chosen by this value',
        bad_operand: 'the function cannot take this value',
        bad_option: 'the function cannot take these options',
        bad_variant_key: 'the key is none the selector chooses by',
        unsupported_operation: 'the function cannot do what its options ask',
        too_many_calls: "the message calls the application's functions over 64 times",
    };
    for (const [kind, said] of Object.entries(words)) {
        expect(new MessageError(kind as ErrorKind, new Place(7, 2), 9).message).toBe(
            `line 2: ${said}`,
        );
    }
});

/** What a `Plural-Forms` header that cannot be read says. */
function refused(header: string): string {
    try {
        PluralForms.parse(header);
    } catch (error) {
        if (error instanceof Unreadable) {
            return `${error.kind}: ${error.message}`;
        }
        throw error;
    }
    throw new Error('the header was read');
}

test('each error of a Plural-Forms header says what the crate says', () => {
    const plural = 'plural=n!=1;';
    expect(refused(`nplurals=2; plural=${'n'.repeat(5200)};`)).toBe(
        'too_long: line 1: the plural forms are longer than 5140 bytes',
    );
    expect(refused(`nplurals=2; plural=${'n+'.repeat(200)}n;`)).toMatch(
        /^too_many: line 1: the expression has more than 256 nodes$/,
    );
    expect(refused(`nplurals=2; plural=${'('.repeat(40)}n${')'.repeat(40)};`)).toMatch(
        /^too_deep: line 1: more than 32 parentheses, `!` and `\?` are open at once$/,
    );
    expect(refused(`nplurals=2; plural=n>99999999999999999999999;`)).toMatch(
        /^too_large: line 1: the number is too large$/,
    );
    expect(refused(`nplurals=2; ${plural} other=1;`)).toMatch(
        /^unknown_field: line 1: the field is neither nplurals nor plural$/,
    );
    expect(refused(`nplurals=2; nplurals=2; ${plural}`)).toMatch(
        /^duplicate_field: line 1: the field is there twice$/,
    );
    expect(refused(plural)).toMatch(/^missing_nplurals: line 1: nplurals is missing$/);
    expect(refused('nplurals=2;')).toMatch(/^missing_plural: line 1: plural is missing$/);
    expect(refused(`nplurals=9; ${plural}`)).toMatch(
        /^forms_out_of_range: line 1: nplurals is not from 1 to 6$/,
    );
});

test('an expression with no value is Unevaluable by name', () => {
    expect(new Unevaluable('division_by_zero').name).toBe('Unevaluable');
});
