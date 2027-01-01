// The setting an edit of a dotenv file is refused at, the keys PHP gives an array's elements once
// one between them is gone, and the refusal a bound of a TOML file came from.
import { TomlError } from '@nightworksio/lunarlight-toml';
import { expect, test } from 'vitest';

import { ConfigError, Limits, Php, get, set } from '../src/index.ts';

/** What `work` is refused with. */
function refused(work: () => unknown): ConfigError {
    try {
        work();
    } catch (error) {
        return error as ConfigError;
    }
    throw new Error('it was not refused');
}

test('the setting that opens a quote is the one that does, and no key alone before it', () => {
    const error = refused(() => set('dotenv', 'ALONE\nOPENS="x\n', ['ADDED'], 'a "b" c'));
    expect([error.reason, error.path, error.line]).toEqual(['unclosed', ['OPENS'], 2]);
    // With no quote open, a file with a key alone takes the value.
    expect(get('dotenv', set('dotenv', 'ALONE\n', ['ADDED'], 'a "b" c'), ['ADDED'])).toBe(
        'a "b" c',
    );
});

test('a line with no key before its separator is no setting', () => {
    for (const line of ['=a', ':a', ' = a']) {
        expect(get('dotenv', `${line}\nK=b\n`, ['K'])).toBe('b');
    }
});

test('an element keeps the key PHP gave it with none written, where what is left gives it that one', () => {
    const without = (array: string, key: string) => {
        const file = Php.read(`<?php return ${array};`);
        file.remove([key]);
        return file.text.slice('<?php return '.length, -1);
    };
    expect(without("['a', 'k' => 'v', 'b']", 'k')).toBe("['a', 'b']");
    expect(without("[7 => 'a', 'k' => 'v', 'b']", 'k')).toBe("[7 => 'a', 'b']");
});

test('a TOML file past a bound is refused with the toml package’s refusal as its cause', () => {
    const error = refused(() => get('toml', 'a = 1\n', ['a'], new Limits().bytes(5)));
    expect(error.cause).toBeInstanceOf(TomlError);
    expect(error.cause).toMatchObject({ kind: 'too_large', limit: 5 });
});
