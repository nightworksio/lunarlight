// The corners of gettext's `Plural-Forms` that the vectors do not ask: what each refusal says, the
// bounds on its nodes and depth, the fields of a header, and the counts its forms are matched by,
// as the Rust crate reads them.
import { expect, test } from 'vitest';

import { PluralForms, Unreadable } from '../src/index.ts';

/** What `read` makes of a value: what it is written back as, or its error. */
function said(read: () => PluralForms | undefined): string | undefined {
    try {
        return read()?.toString();
    } catch (error) {
        if (error instanceof Unreadable) {
            return `${error.kind}: ${error.message}`;
        }
        throw error;
    }
}

test('each refusal says what should be there', () => {
    const cases: [string, string][] = [
        ['nplurals=2; plural=n n;', 'syntax_error: an operator should be here (at byte 21)'],
        ['nplurals=2; plural=n?n;', 'syntax_error: `:` should be here (at byte 22)'],
        ['nplurals=2; plural=(n;', 'syntax_error: `)` should be here (at byte 21)'],
        ['nplurals=2; =1; plural=n;', 'syntax_error: a field name should be here (at byte 12)'],
        ['nplurals 2; plural=n;', 'syntax_error: `=` should be here (at byte 8)'],
        ['nplurals=; plural=n;', 'syntax_error: a number should be here (at byte 9)'],
        ['nplurals=2 x; plural=n;', 'syntax_error: `;` should be here (at byte 11)'],
        ['nplurals=10; plural=0;', 'forms_out_of_range: nplurals is not from 1 to 6 (at byte 9)'],
    ];
    expect(cases.map(([value]) => [value, said(() => PluralForms.parse(value))])).toEqual(cases);
});

test('blanks, zeros and an empty field are passed over', () => {
    const cases: [string, string][] = [
        ['nplurals=2; plural=n ;', 'nplurals=2; plural=n;'],
        ['nplurals=2; plural=(n ) ;', 'nplurals=2; plural=n;'],
        ['nplurals=002; plural=n!=1;', 'nplurals=2; plural=n != 1;'],
        ['nplurals=2; plural=n!=1;;', 'nplurals=2; plural=n != 1;'],
    ];
    expect(cases.map(([value]) => [value, said(() => PluralForms.parse(value))])).toEqual(cases);
});

test('a choice is a node, and is open until its last branch is read', () => {
    const many = `nplurals=2; plural=${'(n?n:n)+'.repeat(51)}(n?n:n);`;
    expect(said(() => PluralForms.parse(many))).toBe(
        'too_many: the expression has more than 256 nodes (at byte 429)',
    );
    const deep = `nplurals=2; plural=${'n?'.repeat(33)}n${':n'.repeat(33)};`;
    expect(said(() => PluralForms.parse(deep))).toBe(
        'too_deep: more than 32 parentheses, `!` and `?` are open at once (at byte 84)',
    );
});

test('the longest value is read, and one byte more is not, alone or in a header', () => {
    const blanks = ' '.repeat(PluralForms.MOST_BYTES - 20);
    const value = `nplurals=2; plural=${blanks}`;
    const header = `A: b\nPlural-Forms:nplurals=1; plural=0${blanks}`;
    const refused = 'too_long: the plural forms are longer than 5140 bytes';
    expect([
        said(() => PluralForms.parse(`${value}n`)),
        said(() => PluralForms.parse(`${value} n`)),
        said(() => PluralForms.fromHeader(header)),
        said(() => PluralForms.fromHeader(`${header} `)),
    ]).toEqual([
        'nplurals=2; plural=n;',
        `${refused} (at byte 0)`,
        'nplurals=1; plural=0;',
        `${refused} (at byte 18)`,
    ]);
});

test('the largest expression is read back from the longer text it is written as', () => {
    const largest = '18446744073709551615';
    const either = `${largest}||`;
    const or = `${largest} || `;
    const close = `nplurals=6;plural=${either.repeat(127)}${largest}`;
    const spaced = `nplurals=6; plural=${or.repeat(127)}${largest};`;
    expect([close.length, spaced.length]).toEqual([2832, 3088]);
    const written = PluralForms.parse(close).toString();
    expect(written).toBe(spaced);
    expect(PluralForms.parse(written).toString()).toBe(written);
    expect(PluralForms.fromHeader(`Plural-Forms: ${written}`)?.toString()).toBe(written);
});

test('`||` and `&&` are the truth of their right operand where the left one does not decide', () => {
    const either = PluralForms.parse('nplurals=2; plural=n==1 || n==2;');
    const both = PluralForms.parse('nplurals=2; plural=n>1 && n<3;');
    expect([0n, 1n, 2n, 3n].map((count) => [either.evaluate(count), both.evaluate(count)])).toEqual(
        [
            [0n, 0n],
            [1n, 0n],
            [1n, 1n],
            [0n, 0n],
        ],
    );
});

test('a field of a header is a name before a `:`, with blanks around it', () => {
    const cases: [string, string | undefined][] = [
        ['Plural-Formsx', undefined],
        ['Plural- Forms: nplurals=1; plural=0', undefined],
        [
            'Plural-Forms  : nplurals=1; plural=0\nplural-forms\t: nplurals=1; plural=0',
            'duplicate_field: the field is there twice (at byte 37)',
        ],
        [':x\n \t:y\nPlural-Forms: nplurals=1; plural=0\n', 'nplurals=1; plural=0;'],
    ];
    expect(cases.map(([header]) => [header, said(() => PluralForms.fromHeader(header))])).toEqual(
        cases,
    );
});

test('the forms are matched by the counts to 1000', () => {
    const forms = (value: string) => PluralForms.parse(value).categories('en').forms;
    expect(forms('nplurals=2; plural=n==1000 ? 1 : 0;')).toEqual([['one', 'other'], ['other']]);
    expect(forms('nplurals=2; plural=n==1001 ? 1 : 0;')).toEqual([['one', 'other'], []]);
});
