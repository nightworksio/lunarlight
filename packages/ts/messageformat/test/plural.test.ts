// What the vectors do not ask of plural rules, a number and gettext's forms: the values JavaScript
// gives them, and their refusals.
import { Place } from '@nightworksio/lunarlight-lines';
import { Tag, TagError } from '@nightworksio/lunarlight-locale';
import { codes } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import { MessageNumber, PluralForms, PluralRules, Unevaluable, Unreadable } from '../src/index.ts';
import { find } from '../src/plural.ts';

const { CATALOG } = codes('https://acme.example/errors', {
    CATALOG: { code: 'ACME-2', status: 422, title: 'A catalog is wrong', docs: 'Correct it.' },
});

test('a number is what JavaScript gives', () => {
    const rules = PluralRules.cardinal('en');
    expect([
        rules.category(1),
        rules.category(1.5),
        rules.category('1.0'),
        rules.category(MessageNumber.of('1.0')),
        rules.category(0),
        rules.category(1n),
    ]).toEqual(['one', 'other', 'other', 'other', 'other', 'one']);
    const ordinal = PluralRules.ordinal('en');
    expect([
        ordinal.category(21),
        ordinal.category('22'),
        ordinal.category(23.0),
        ordinal.category(MessageNumber.of('24')),
    ]).toEqual(['one', 'two', 'few', 'other']);
});

test('a number is asked by its operands whole, however long it is, and without its sign', () => {
    const russian = PluralRules.cardinal('ru');
    expect([
        russian.category(`1${'0'.repeat(19)}1`),
        russian.category('1000000001'),
        PluralRules.cardinal('en').category('-1'),
        PluralRules.cardinal('fr').category('1000000'),
    ]).toEqual(['one', 'one', 'one', 'many']);
    // The digits after the point, without the zeros at their end, are 1 of 0.10.
    const icelandic = PluralRules.cardinal('is');
    expect([icelandic.category('0.10'), icelandic.category('0.11')]).toEqual(['one', 'other']);
});

test('a locale is found with its region, and one with no language has the rules of none', () => {
    expect([
        PluralRules.cardinal('pt-PT').category(0),
        PluralRules.cardinal('pt').category(0),
        PluralRules.cardinal('x-ours').category(1),
    ]).toEqual(['other', 'one', 'other']);
});

test('the categories have their first numbers', () => {
    expect(PluralRules.cardinal('en').categories()).toEqual([
        ['one', '1'],
        ['other', '0'],
    ]);
    expect(PluralRules.ordinal('en').categories()).toEqual([
        ['one', '1'],
        ['two', '2'],
        ['few', '3'],
        ['other', '0'],
    ]);
    expect(PluralRules.cardinal('tlh').categories()).toEqual([['other', '0']]);
    expect(PluralRules.cardinal('ja').categories()).toEqual([['other', '0']]);
    for (const none of ['und', 'x-abc', 'i-default']) {
        expect(PluralRules.cardinal(none).categories()).toEqual([['other', '0']]);
    }
    expect(find('nothing', Tag.parse('en'))).toBeUndefined();
    expect(
        PluralRules.cardinal('pt-PT')
            .categories()
            .map(([category]) => category),
    ).toEqual(['one', 'many', 'other']);
});

test("each category has CLDR's samples", () => {
    const written = ({ first, last }: { first: string; last: string }): string =>
        first === last ? first : `${first}~${last}`;
    const russian = new Map(PluralRules.cardinal('ru').samples());
    expect([...russian.keys()]).toEqual(['one', 'few', 'many', 'other']);
    const one = russian.get('one');
    expect(one?.integers.map(written)).toEqual(['1', '21', '31', '41', '51', '61', '71', '81']);
    expect(one?.moreIntegers).toBe(true);
    expect(one?.decimals).toEqual([]);
    expect(one?.moreDecimals).toBe(false);
    expect(russian.get('few')?.integers[0]).toEqual({ first: '2', last: '4' });
    expect(russian.get('other')?.integers).toEqual([]);
    const many = new Map(PluralRules.cardinal('fr').samples()).get('many');
    expect(many?.integers.map(written)).toEqual(['1000000']);
    expect(many?.moreIntegers).toBe(true);
    expect(many?.decimals).toEqual([]);
    expect(many?.moreDecimals).toBe(true);
    expect(
        PluralRules.ordinal('xx')
            .samples()
            .map(([category]) => category),
    ).toEqual(['other']);
});

test('what is no number is refused', () => {
    const rules = PluralRules.cardinal('en');
    expect(() => rules.category('01')).toThrow(new RangeError('01 is not a number'));
    expect(() => rules.category(Infinity)).toThrow(
        new RangeError('inf is not a number a message is given'),
    );
    expect(() => rules.category(['1'] as unknown as string)).toThrow(
        new TypeError('a number was expected'),
    );
    expect(() => PluralRules.cardinal('')).toThrow(TagError);
    expect(() => PluralRules.ordinal('-')).toThrow(TagError);
});

test('a number is written as it was given', () => {
    expect(
        ['1.0', '-1.50', '1e3', '1.2E-3', '0'].map((one) => String(MessageNumber.of(one))),
    ).toEqual(['1.0', '-1.50', '1000', '0.0012', '0']);
    expect(JSON.stringify({ n: MessageNumber.of('1.0') })).toBe('{"n":"1.0"}');
    for (const text of ['01', '.5', '+1', '', '1e400']) {
        expect(() => MessageNumber.of(text)).toThrow(new RangeError(`${text} is not a number`));
    }
});

test('forms are read and written back', () => {
    const forms = PluralForms.parse(
        'nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n != 0 ? 1 : 2;',
    );
    expect(forms.nplurals).toBe(3);
    expect(forms.toString()).toBe(
        'nplurals=3; plural=n % 10 == 1 && n % 100 != 11 ? 0 : n != 0 ? 1 : 2;',
    );
    expect([forms.evaluate('21'), forms.evaluate(5n), forms.evaluate('0')]).toEqual([0n, 1n, 2n]);
    expect([forms.form('21'), forms.form(5n), forms.form('0')]).toEqual([0, 1, 2]);
    expect(PluralForms.parse('nplurals=3; plural=n != 1;').categories('en')).toEqual({
        forms: [['one'], ['other'], []],
        names: ['one', 'other', null],
        findings: [{ kind: 'unused_form', form: 2 }],
        agrees: false,
    });
    expect(PluralForms.parse('nplurals=2; plural=n != 1;').categories('en').agrees).toBe(true);
    expect(() => forms.categories('')).toThrow(TagError);
    expect(
        PluralForms.parse('nplurals=1; plural=!(n);').toString() +
            PluralForms.parse('nplurals=1; plural=(n ? 1 : 0) ? (1 - (n - 2)) : !!n;').toString(),
    ).toBe('nplurals=1; plural=!n;nplurals=1; plural=(n ? 1 : 0) ? 1 - (n - 2) : !!n;');
});

test('a count is 64 bits', () => {
    const forms = PluralForms.parse('nplurals=2; plural=n - 1;');
    expect(forms.evaluate('0')).toBe(18446744073709551615n);
    expect(forms.evaluate(18446744073709551615n)).toBe(18446744073709551614n);
    expect(forms.form('0')).toBe(0);
    expect(forms.form('2')).toBe(1);
    const said =
        ' is no count: a count is a whole number from 0 to 18446744073709551615, in decimal';
    for (const count of [
        '',
        '-1',
        '1.0',
        '+1',
        ' 1',
        '1\n',
        '18446744073709551616',
        -1n,
        1n << 64n,
    ]) {
        const refused = thrown(() => forms.evaluate(count));
        expect(refused).toBeInstanceOf(RangeError);
        expect((refused as Error).message.endsWith(said)).toBe(true);
        expect(() => forms.form(count)).toThrow(RangeError);
    }
    expect(() => forms.evaluate('18446744073709551616')).toThrow(
        new RangeError(`"18446744073709551616"${said}`),
    );
    expect(() => forms.evaluate('1\u0001')).toThrow(new RangeError(`"1\\u{1}"${said}`));
    expect(() => forms.evaluate(-1n)).toThrow(new RangeError(`"-1"${said}`));
    expect(PluralForms.count('007')).toBe(7n);
});

test('an expression with no value says why', () => {
    const divides = PluralForms.parse('nplurals=2; plural=n / (n - 1);');
    const unevaluable = thrown(() => divides.evaluate('1'));
    expect(unevaluable).toBeInstanceOf(Unevaluable);
    expect((unevaluable as Unevaluable).kind).toBe('division_by_zero');
    expect((unevaluable as Unevaluable).message).toBe('the expression divides by zero');
    expect(divides.form('1')).toBe(0);
    const remainder = PluralForms.parse('nplurals=2; plural=n % 0;');
    expect((thrown(() => remainder.evaluate('1')) as Unevaluable).kind).toBe('division_by_zero');
    const deep = PluralForms.parse(`nplurals=2; plural=${'n + '.repeat(100)}n;`);
    const tooDeep = thrown(() => deep.evaluate('1')) as Unevaluable;
    expect(tooDeep.kind).toBe('too_deep');
    expect(tooDeep.message).toBe('the expression is more than 100 nodes deep');
    const problem = tooDeep.explain(CATALOG);
    expect([problem.what, problem.means, problem.todo, problem.detail]).toEqual([
        'The Plural-Forms expression has no value for a count.',
        'gettext shows the first form for that count.',
        'Correct the expression of the header.',
        'the expression is more than 100 nodes deep',
    ]);
});

test('forms that cannot be read are refused', () => {
    const unreadable = thrown(() => PluralForms.parse('nplurals=7; plural=n;')) as Unreadable;
    expect(unreadable).toBeInstanceOf(Unreadable);
    expect(unreadable.errors).toEqual([
        { kind: 'forms_out_of_range', place: new Place(9, 1), start: 9, end: 10 },
    ]);
    expect(unreadable.kind).toBe('forms_out_of_range');
    expect(unreadable.message).toBe('line 1: nplurals is not from 1 to 6');
    const problem = unreadable.explain(CATALOG);
    expect([problem.what, problem.means, problem.todo, problem.detail]).toEqual([
        'The Plural-Forms header of the catalog cannot be read.',
        'gettext would take another form for some counts than the header means.',
        'Correct the header there.',
        'line 1: nplurals is not from 1 to 6',
    ]);
    const syntax = thrown(() => PluralForms.parse('nplurals=2; plural=n +;')) as Unreadable;
    expect(syntax.message).toBe('line 1: an operand should be here');
    expect((thrown(() => PluralForms.parse('nplurals=2; plural=é;')) as Unreadable).errors).toEqual(
        [
            {
                kind: 'syntax_error',
                place: new Place(19, 1),
                start: 19,
                end: 21,
                expected: 'operand',
            },
        ],
    );
});

test('a header may have no forms', () => {
    expect(PluralForms.fromHeader('Content-Type: text/plain; charset=UTF-8\n')).toBeUndefined();
    const forms = PluralForms.fromHeader('Language: fr\nplural-forms: nplurals=2; plural=n > 1;\n');
    expect(forms?.toString()).toBe('nplurals=2; plural=n > 1;');
    const twice = 'Plural-Forms: nplurals=1; plural=0;\n \tPLURAL-FORMS : nplurals=1; plural=0;\n';
    expect((thrown(() => PluralForms.fromHeader(twice)) as Unreadable).errors).toEqual([
        { kind: 'duplicate_field', place: new Place(38, 2), start: 38, end: 50 },
    ]);
    expect(PluralForms.fromHeader('Plural-FormsK: nplurals=1; plural=0;')).toBeUndefined();
});

test('the bounds are the Rust crate’s', () => {
    expect([
        PluralForms.MOST_BYTES,
        PluralForms.MOST_NODES,
        PluralForms.MOST_DEPTH,
        PluralForms.MOST_FORMS,
        PluralForms.EVALUATED_DEPTH,
    ]).toEqual([5140, 256, 32, 6, 100]);
});
