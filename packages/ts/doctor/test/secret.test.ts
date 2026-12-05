import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { REDACTED, Secret, SecretText } from '../src/index.ts';

const VALUE = 'specimen-value-1234';

test('a secret is shown as its redaction, named where it has a name', () => {
    const plain = new Secret(VALUE);
    const named = new Secret(VALUE, 'CACHE_KEY');
    expect(REDACTED).toBe('[REDACTED]');
    expect([String(plain), JSON.stringify(plain), inspect(plain)]).toEqual([
        '[REDACTED]',
        '"[REDACTED]"',
        '[REDACTED]',
    ]);
    expect([String(named), JSON.stringify({ named }), inspect({ named })]).toEqual([
        '[REDACTED:CACHE_KEY]',
        '{"named":"[REDACTED:CACHE_KEY]"}',
        '{ named: [REDACTED:CACHE_KEY] }',
    ]);
    expect(Object.keys(plain)).toEqual(['name']);
    expect([plain.name, named.name]).toEqual([undefined, 'CACHE_KEY']);
    expect(named.expose()).toBe(VALUE);
});

test('a text keeps its secrets apart from its plain pieces and redacts only those', () => {
    const empty = new SecretText();
    expect(empty.segments).toEqual([]);
    const text = empty.then('Bot ').thenSecret(new Secret(VALUE)).then('!');
    expect(empty.segments).toEqual([]);
    expect(text.segments).toHaveLength(3);
    expect(Object.isFrozen(text.segments)).toBe(true);
    expect([text.redacted(), String(text), JSON.stringify({ text }), inspect(text)]).toEqual([
        'Bot [REDACTED]!',
        'Bot [REDACTED]!',
        '{"text":"Bot [REDACTED]!"}',
        'Bot [REDACTED]!',
    ]);
    expect(inspect({ text }, { depth: 5 })).not.toContain(VALUE);
});
