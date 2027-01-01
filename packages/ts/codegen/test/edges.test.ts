// What the languages write at the edges of what they are asked: the least number of a width, a
// default of another type, and a secret that is all of a type or within one that may be null.
import { Limits, Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { Generator, type Language, type Options, Shown } from '../src/index.ts';

/** The texts `language` writes the types of `definitions` in, one after another. */
function written(language: Language, definitions: object, options: Options = {}): string {
    const read = Schema.readAll(
        '',
        [['', JSON.stringify({ $defs: definitions })]],
        new Limits(),
        'x-secret',
    );
    return new Generator(language, options)
        .files(read.model())
        .map(({ text }) => text)
        .join('\n');
}

const SECRET = { type: 'string', 'x-secret': true };

/** An object of `properties` that takes no other, or what `rest` says. */
function object(properties: object, rest: object | boolean = false): object {
    return { type: 'object', properties, additionalProperties: rest };
}

/** The variant of a union whose member `Kind` is `kind`, and whose member `n` has a default. */
function variant(kind: string, rest: object | boolean = false): object {
    const properties = { Kind: { const: kind }, n: { type: 'string', default: 'x' } };
    return { ...object(properties, rest), required: ['Kind'] };
}

test("a name of phpstan's is free in every language but in PHP's shapes", () => {
    const number = { Number: object({ a: { type: 'string' } }) };
    expect(written('python', number, { shapes: true })).toContain('class Number(');
    expect(written('php', number)).toContain('class Number\n');
    expect(written('php', number, { shapes: true })).toContain('@phpstan-type Number_ ');
});

test('a default is taken where the field holds it, the least of its width too', () => {
    const fields = object({
        least: { type: 'integer', format: 'int8', default: -128 },
        under: { type: 'integer', format: 'int8', default: -129 },
        text: { type: 'string', default: [] },
        flag: { type: 'string', default: true },
    });
    const python = written('python', { A: fields }, { defaults: true });
    for (const line of [
        'least: int = -128',
        'under: int | _Unset = _UNSET',
        'text: str | _Unset = _UNSET',
        'flag: str | _Unset = _UNSET',
    ]) {
        expect(python).toContain(`    ${line}\n`);
    }
});

test('a class whose every field has a default asks for no value of a field left out', () => {
    const fields = object({ a: { type: 'string', default: 'x' } });
    expect(written('python', { A: fields }, { defaults: true })).not.toContain('_Unset');
    expect(written('php', { A: fields }, { defaults: true })).not.toContain('_Unset');
    expect(written('python', { A: fields })).toContain('_Unset');
    expect(written('php', { A: fields })).toContain('_Unset');
});

test('a default is no part of a shape, so none is written where shapes are asked for', () => {
    const fields = object({ a: { type: 'string', default: 'x' } });
    for (const language of ['python', 'php'] as const) {
        const shapes = written(language, { A: fields }, { shapes: true });
        expect(written(language, { A: fields }, { shapes: true, defaults: true })).toBe(shapes);
    }
});

test('a dict says which of its members to leave out, and no member that holds no secret', () => {
    const said = (rest: object): string =>
        written(
            'python',
            { A: object({ key: SECRET }, rest) },
            { shapes: true, shapesWithSecrets: true },
        );
    expect(said({ type: 'string' })).toContain('or leave out `key`.');
    expect(said(SECRET)).toContain('or leave out `key`, every member not named here.');
});

test('a class that is a secret whole prints none of what it holds', () => {
    const whole = { ...object({ a: { type: 'string' } }, { type: 'string' }), 'x-secret': true };
    expect(written('python', { A: whole })).toContain(
        'rest: dict[str, str] = ' +
            '_dataclasses.field(default_factory=dict, repr=False, metadata={"rest": True})\n',
    );
    const union = { oneOf: [variant('a'), variant('b')], 'x-secret': true };
    expect(written('python', { A: union })).toContain(
        'kind: _typing.Literal["a"] = ' +
            '_dataclasses.field(default="a", repr=False, metadata={"json": "Kind"})\n',
    );
});

test('an enum refuses what it does not know where no variant takes it', () => {
    const rust = (...variants: object[]): string =>
        written('rust', { A: { oneOf: variants } }, { fieldsInPlace: true });
    const refused = '#[serde(deny_unknown_fields)]';
    expect(rust(variant('a'), variant('b'))).toContain(refused);
    expect(rust(variant('a'), variant('b', true))).not.toContain(refused);
});

test('the function of a default is called by its field, and by the next number where taken', () => {
    const union = { oneOf: [variant('a'), variant('b'), variant('c')] };
    const numbered = written('rust', { A: union }, { fieldsInPlace: true, defaults: true });
    expect([...numbered.matchAll(/fn (\w+)\(\) ->/gu)].map(([, name]) => name)).toEqual([
        '_default_n',
        '_default_n_2',
        '_default_n_3',
    ]);
    // `type` is written `r#type`, and a function's name takes the word without its `r#`.
    const raw = object({ type: { type: 'string', default: 'x' } });
    expect(written('rust', { A: raw }, { defaults: true })).toContain('fn _default_type() ->');
});

test('a list of secrets that may be null is refused without a word of what it holds', () => {
    const list = { type: ['array', 'null'], items: SECRET };
    expect(written('rust', { A: list })).toContain('.map(Self).map_err(super::_unsaid)');
    const open = { type: ['array', 'null'], items: { type: 'string' } };
    expect(written('rust', { A: open })).not.toContain('_unsaid');
});

test('a refusal of shapes names the types that hold a secret themselves, and no other', () => {
    const types = {
        Plain: { type: 'string' },
        Holds: object({ key: SECRET }),
        Names: object({ holds: { $ref: '#/$defs/Holds' } }),
    };
    expect(() => written('python', types, { shapes: true })).toThrow(new Shown(['Holds']));
});
