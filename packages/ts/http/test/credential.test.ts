import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Credential, CredentialError } from '../src/index.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

function refused(text: string): CredentialError {
    try {
        Credential.of(Secret.of(text));
    } catch (error) {
        if (error instanceof CredentialError) {
            return error;
        }
        throw error;
    }
    throw new Error(`${JSON.stringify(text)} was taken`);
}

test('a credential is printable ASCII and spaces within', () => {
    for (const text of ['a', 'hunter2', 'eyJhbGciOiJFUzI1NiJ9.e30.c2ln', '!"#~', 'two words']) {
        expect(Credential.of(Secret.of(text)).secret().expose()).toBe(text);
        expect(Credential.refusal(text)).toBeUndefined();
    }
});

test('a credential a header would cut or read otherwise is refused where it goes wrong', () => {
    for (const [text, kind, at] of [
        ['', 'empty', 0],
        ['hunter2\n', 'character', 7],
        ['hunter2\r\nX-Other: 1', 'character', 7],
        ['a\tb', 'character', 1],
        ['a\0', 'character', 1],
        ['a\u007f', 'character', 1],
        [' a', 'character', 0],
        ['a ', 'character', 1],
        [' ', 'character', 0],
        ['café', 'character', 3],
        ['a\u0085', 'character', 1],
    ] as const) {
        const error = refused(text);
        expect([error.kind, error.at], JSON.stringify(text)).toEqual([kind, at]);
        // Asked without a throw, it is answered alike.
        expect(Credential.refusal(text), JSON.stringify(text)).toEqual(error);
    }
});

test('a refusal says why and where and never what', () => {
    const error = refused('hunter2\n');
    expect(error.message).toBe(
        'a credential is printable ASCII and spaces, with no space at an end, at byte 7',
    );
    expect(error.name).toBe('CredentialError');
    expect(refused('').message).toBe('a credential is not empty, at byte 0');
});

test("a component's refusal is said in one sentence naming nothing of it", () => {
    expect(Credential.REFUSED).toBe(
        'the credential is empty, or holds a character its header cannot carry as it is written',
    );
    expect(Credential.refused().english).toBe(Credential.REFUSED);
    expect(Credential.refused().said.id).toBe('http.credential.refused');
    const [what, means, todo] = Credential.EXPLAINED;
    expect(what).toBe('A credential could not be carried in a header as it is.');
    expect(means).toBe('No request carries it, so it is sent nowhere.');
    expect(todo).toBe(
        'Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.',
    );
});

test('a credential is written alone or under its scheme and shown redacted', () => {
    const credential = Credential.of(Secret.named('TOKEN', 'hunter2'));
    expect(credential.value().expose()).toBe('hunter2');
    expect(credential.value().redacted()).toBe('[REDACTED:TOKEN]');
    expect(credential.under('Bearer').expose()).toBe('Bearer hunter2');
    expect(credential.under('Bearer').redacted()).toBe('Bearer [REDACTED:TOKEN]');
});

test('a credential never prints', () => {
    const credential = Credential.of(Secret.named('TOKEN', 'hunter2'));
    expect(credential.redacted()).toBe('[REDACTED:TOKEN]');
    for (const shown of [
        String(credential),
        JSON.stringify(credential),
        inspect(credential),
        inspect({ credential }),
    ]) {
        expect(shown).not.toContain('hunter2');
        expect(shown).toContain('[REDACTED:TOKEN]');
    }
    expect(JSON.stringify({ credential })).toBe('{"credential":"[REDACTED:TOKEN]"}');
    expect(String(Credential.of(Secret.of('hunter2')))).toBe('[REDACTED]');
});

test('what a refused credential is explained as is the same as text and as messages', () => {
    const explained = Credential.explained();
    expect(explained.map(({ english }) => english)).toEqual(Credential.EXPLAINED);
    expect(JSON.stringify(explained[0].said)).toBe(
        '{"id":"http.explained.credential.what","arguments":{}}',
    );
});
