import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import {
    KindedError,
    Message,
    kindsOf,
    privately,
    publicly,
    saysOf,
    text,
    whole,
} from '../src/index.ts';

type Kind = 'closed' | 'too_long';

const SAID: Readonly<Record<Kind, () => Message>> = {
    closed: () => new Message('acme.kind.closed', 'it is closed'),
    too_long: () => new Message('acme.kind.too_long', 'it is too long'),
};

/** An error as a component writes one, which reads what it says back. */
class AcmeError extends KindedError<Kind> {
    override readonly name = 'AcmeError';

    detail(): Message {
        return this.told;
    }
}

test('an error holds its kind and what it says, its English its message', () => {
    const message = new Message('acme.path', '/home/robert is closed', [
        publicly('most', whole(3)),
        privately('path', text('/home/robert')),
    ]);
    const error = new AcmeError('closed', message);
    expect(error).toBeInstanceOf(Error);
    expect([error.name, error.kind, error.message]).toEqual([
        'AcmeError',
        'closed',
        '/home/robert is closed',
    ]);
    expect(error.said).toBe(message.said);
    expect(error.detail()).toBe(message);
    expect(error.cause).toBeUndefined();
    expect(String(error)).toBe('AcmeError: /home/robert is closed');
});

test('an error carries what caused it', () => {
    const cause = new Error('underneath');
    expect(new AcmeError('closed', SAID.closed(), { cause }).cause).toBe(cause);
});

test('what an error told is no property, so JSON and an inspector show none of it', () => {
    const error = new AcmeError(
        'closed',
        new Message('acme.path', '/home/robert is closed', [
            privately('path', text('/home/robert')),
        ]),
    );
    expect(Object.keys(error)).toEqual(['kind', 'said', 'name']);
    expect(JSON.stringify(error)).toBe(
        '{"kind":"closed","said":{"id":"acme.path","arguments":{"path":null}},"name":"AcmeError"}',
    );
    expect(inspect(error)).not.toContain('Message');
});

test('the kinds of a table are its keys in its order, and each says its English', () => {
    expect(kindsOf(SAID)).toEqual(['closed', 'too_long']);
    expect(kindsOf({})).toEqual([]);
    const says = saysOf(SAID);
    expect(says('closed')).toBe('it is closed');
    expect(says('too_long')).toBe('it is too long');
});
