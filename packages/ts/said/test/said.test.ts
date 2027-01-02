import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import {
    type Given,
    Message,
    Said,
    Sentence,
    bytes,
    decimal,
    grouped,
    instant,
    lasting,
    list,
    many,
    messageOf,
    name,
    nested,
    one,
    phrase,
    privately,
    publicly,
    quoted,
    text,
    whole,
} from '../src/index.ts';

const inner = new Said('acme.inner', [
    publicly('kind', name('plain')),
    privately('path', text('/home/robert')),
]);
const outer = new Said('acme.outer', [
    publicly('most', whole(3)),
    privately('name', text('Robert')),
    publicly('because', nested(inner)),
]);

test('what is shown holds no private argument, however deep', () => {
    expect(outer.given.map((given) => given.name)).toEqual(['most', 'name', 'because']);
    expect(outer.given[1]?.argument).toEqual({ kind: 'text', value: 'Robert' });
    const shown = outer.shown();
    expect(shown.id).toBe('acme.outer');
    expect(shown.given.map((given) => given.marking)).toEqual(['public', 'private', 'public']);
    expect(shown.given[0]?.argument).toEqual({ kind: 'whole', value: 3n });
    expect(shown.given[1]?.argument).toEqual({ kind: 'withheld' });
    const because = shown.given[2]?.argument;
    const said = because?.kind === 'said' ? because.value : new Said('none');
    expect(said.given.map((given) => given.argument)).toEqual([
        { kind: 'name', value: 'plain' },
        { kind: 'withheld' },
    ]);
    // A value withheld already is written as one that is private.
    const again = new Said('acme.again', [publicly('path', { kind: 'withheld' })]);
    expect(JSON.stringify(again)).toBe('{"id":"acme.again","arguments":{"path":null}}');
});

test('what was said is a field for its id and each public argument, however deep', () => {
    expect(outer.fields()).toEqual([
        ['message.id', 'acme.outer'],
        ['message.arguments.most', 3],
        ['message.arguments.because.id', 'acme.inner'],
        ['message.arguments.because.arguments.kind', 'plain'],
    ]);
    const hidden = new Said('acme.hidden', [
        privately('because', nested(inner)),
        publicly('gone', { kind: 'withheld' }),
    ]);
    expect(hidden.fields()).toEqual([['message.id', 'acme.hidden']]);
    expect(outer.shown().fields()).toEqual(outer.fields());
});

test('an inspector lists no argument', () => {
    expect(inspect(outer)).toBe("Said { id: 'acme.outer' }");
});

test('a message is its English and what was said', () => {
    const plain = new Message('acme.closed', 'it is closed');
    expect([plain.english, String(plain), plain.said.id]).toEqual([
        'it is closed',
        'it is closed',
        'acme.closed',
    ]);
    expect(plain.said.given).toEqual([]);
    const long = new Message('acme.long', `${quoted('a\n')} is long`, [
        privately('name', text('a\n')),
    ]);
    expect(long.english).toBe(String.raw`"a\n" is long`);
    expect(JSON.stringify(long.said)).toBe('{"id":"acme.long","arguments":{"name":null}}');
});

test('a message shows its private arguments to no JSON and no inspector', () => {
    const message = new Message('acme.path', '/home/robert is gone', [
        privately('path', text('/home/robert')),
    ]);
    expect(JSON.stringify({ message })).toBe(
        '{"message":{"said":{"id":"acme.path","arguments":{"path":null}}}}',
    );
    expect(inspect(message)).toBe("Message { said: Said { id: 'acme.path' } }");
});

test('an argument named as the prototype is one like any other', () => {
    const said = new Said('acme.odd', [publicly('__proto__', text('x'))]);
    expect(JSON.stringify(said)).toBe('{"id":"acme.odd","arguments":{"__proto__":"x"}}');
});

test('a message with a private argument is no sentence', () => {
    const because = new Sentence('acme.because', 'it is closed');
    const what = new Sentence('acme.what', `Not sent: ${because.english}.`, [
        publicly('because', nested(because.said)),
    ]);
    expect([what.english, what.open()]).toEqual(['Not sent: it is closed.', what.said]);
    const refused = new TypeError(
        'acme.what has a private argument, so it is no sentence for a stranger',
    );
    for (const given of [
        privately('path', text('/run')),
        publicly('because', nested(outer)),
        publicly('path', { kind: 'withheld' }),
    ]) {
        expect(() => new Sentence('acme.what', 'Not sent.', [given])).toThrow(refused);
    }
});

test('a sentence keeps its arguments as they were when it was checked', () => {
    const path = publicly('path', text('/run'));
    const given: Given[] = [path];
    const sentence = new Sentence('acme.what', 'Not sent.', given);
    Object.assign(path, { marking: 'private' });
    given.push(privately('key', text('secret')));
    expect(sentence.said.isOpen()).toBe(true);
    expect(sentence.said.given).toEqual([publicly('path', text('/run'))]);
    expect(Object.isFrozen(sentence.said.given)).toBe(true);
    expect(Object.isFrozen(sentence.said.given[0])).toBe(true);
    const held = publicly('path', text('/run'));
    const frozen = new Sentence('acme.what', 'Not sent.', Object.freeze([held]));
    Object.assign(held, { marking: 'private' });
    expect(frozen.said.isOpen()).toBe(true);
});

test('a frozen list of which one argument is not frozen is copied', () => {
    const loose = publicly('path', text('/run'));
    const given = Object.freeze([Object.freeze(publicly('name', text('a'))), loose]);
    const sentence = new Sentence('acme.what', 'Not sent.', given);
    Object.assign(loose, { marking: 'private' });
    expect(sentence.said.isOpen()).toBe(true);
});

test('a number that is not whole, or not held exactly, is no argument', () => {
    for (const value of [1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 53]) {
        expect(() => whole(value), String(value)).toThrow(
            new RangeError(`${String(value)} is no whole number a number holds exactly`),
        );
        expect(() => bytes(value), String(value)).toThrow(RangeError);
    }
    expect(whole(2n ** 64n)).toEqual({ kind: 'whole', value: 2n ** 64n });
    expect(bytes(5)).toEqual({ kind: 'bytes', value: 5n });
    for (const value of [-1, 0.5, Number.NaN]) {
        expect(() => lasting(value), String(value)).toThrow(
            new RangeError(`${String(value)} is no length of time in milliseconds`),
        );
    }
    expect(lasting(0)).toEqual({ kind: 'lasting', value: 0 });
    expect(grouped(65_536)).toBe('65,536');
    expect([0, 12, 123, 1_234, 1_234_567n, -123, -123_456].map(grouped)).toEqual([
        '0',
        '12',
        '123',
        '1,234',
        '1,234,567',
        '-123',
        '-123,456',
    ]);
    expect(decimal('1.10')).toEqual({ kind: 'decimal', value: '1.10' });
    expect(decimal('12.5')).toEqual({ kind: 'decimal', value: '12.5' });
});

/**
 * A message with an argument of a text, of a list, of a phrase, of a name and of another message.
 */
const every = () =>
    new Said('acme.outer', [
        ...outer.given,
        publicly('texts', list(['a', 'b'])),
        privately('p', text('c')),
        publicly('phrase', phrase('wait')),
    ]);

test('each text is held wherever it is, whoever may see it', () => {
    const seen: string[] = [];
    const held = every().withTexts((one) => {
        seen.push(one);
        return one.toUpperCase();
    });
    expect(seen).toEqual(['Robert', '/home/robert', 'a', 'b', 'c', 'wait']);
    expect(held.id).toBe('acme.outer');
    expect(held.given.filter(({ argument }) => argument.kind !== 'said')).toEqual([
        publicly('most', whole(3)),
        privately('name', text('ROBERT')),
        publicly('texts', list(['A', 'B'])),
        privately('p', text('C')),
        publicly('phrase', phrase('WAIT')),
    ]);
    const [within] = held.given.flatMap(({ argument }) =>
        argument.kind === 'said' ? [argument.value] : [],
    );
    expect(within?.given).toEqual([
        publicly('kind', name('plain')),
        privately('path', text('/HOME/ROBERT')),
    ]);
});

test('a message without its values keeps its names', () => {
    const bare = every().withoutValues();
    const withheld = { kind: 'withheld' } as const;
    expect(bare.given.filter(({ argument }) => argument.kind !== 'said')).toEqual([
        publicly('most', withheld),
        privately('name', withheld),
        publicly('texts', withheld),
        privately('p', withheld),
        publicly('phrase', withheld),
    ]);
    const [within] = bare.given.flatMap(({ argument }) =>
        argument.kind === 'said' ? [argument.value] : [],
    );
    expect(within?.given).toEqual([publicly('kind', name('plain')), privately('path', withheld)]);
});

test('an instant is the whole of its text', () => {
    const value = '2026-01-02T15:04:06Z';
    expect(instant(value)).toEqual({ kind: 'instant', value });
    expect([instant(`at ${value}`), instant(`${value} or so`)]).toEqual([undefined, undefined]);
});

test('english counts one alone in the singular', () => {
    const counts = [-2, -1, 0, 1, 2, 11, 1n, 10n];
    const ones = [false, true, false, true, false, false, true, false];
    expect(counts.map(one)).toEqual(ones);
    expect(counts.map(many)).toEqual(ones.map((single) => !single));
});

test('a list is held as it was given', () => {
    const texts = ['a', 'b'];
    const argument = list(texts);
    texts.push('c');
    expect(argument).toEqual({ kind: 'list', value: ['a', 'b'] });
});

test('what an error says is a message to say within another', () => {
    const said = new Said('acme.inner', [privately('path', text('/home/robert'))]);
    const message = messageOf(Object.assign(new Error('no /home/robert'), { said }));
    expect(message).toBeInstanceOf(Message);
    expect(message.english).toBe('no /home/robert');
    expect(message.said).toEqual(said);
    expect(message.said.given).toBe(said.given);
});
