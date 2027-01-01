import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    connected,
    HttpError,
    refusedBeforeSending,
    UNANSWERED,
    UNCONNECTED,
    type Unanswered,
    unansweredSays,
    unsent,
} from '../src/index.ts';

test('each way to go unanswered reads as a sentence', () => {
    const ways: Unanswered[] = ['unsendable', 'refused', 'unconnected', 'broken', 'timed_out'];
    expect([UNANSWERED, Object.isFrozen(UNANSWERED)]).toEqual([ways, true]);
    expect(ways.map((way) => new HttpError(way, 'https://api.example/', 'why').message)).toEqual([
        'https://api.example/ cannot be sent as it is written: why',
        'https://api.example/ may not be reached: why',
        'https://api.example/ could not be reached: why',
        'https://api.example/ broke off before it answered: why',
        'https://api.example/ did not answer in time: why',
    ]);
    expect(ways.map(unansweredSays)).toEqual([
        'cannot be sent as it is written',
        'may not be reached',
        'could not be reached',
        'broke off before it answered',
        'did not answer in time',
    ]);
});

test('each way says whether the request left, was refused before it did, or connected', () => {
    expect(
        UNANSWERED.map((way) => [unsent(way), refusedBeforeSending(way), connected(way)]),
    ).toEqual([
        [true, true, false],
        [true, true, false],
        [true, false, false],
        [false, false, true],
        [false, false, true],
    ]);
});

test('a connection not made says why, and no other failure does', () => {
    expect([UNCONNECTED, Object.isFrozen(UNCONNECTED)]).toEqual([
        ['timed_out', 'untrusted', 'other'],
        true,
    ]);
    for (const why of UNCONNECTED) {
        const error = HttpError.unconnecting('https://api.example/', why, 'said so');
        expect([error.kind, error.unconnected, error.attempts, error.message]).toEqual([
            'unconnected',
            why,
            1,
            'https://api.example/ could not be reached: said so',
        ]);
        const again = error.after(2);
        expect([again.unconnected, again.attempts]).toEqual([why, 2]);
    }
    expect(
        UNANSWERED.map((way) => new HttpError(way, 'https://api.example/', 'why').unconnected),
    ).toEqual([undefined, undefined, 'other', undefined, undefined]);
});

test('an error tried again keeps what it said, and withholds a password', () => {
    const error = new HttpError('timed_out', 'https://user:hunter2@api.example/', 'no answer');
    expect(`${error.message}${error.url}`).not.toContain('hunter2');
    const again = error.after(3);
    expect([again.kind, again.url, again.reason, again.attempts, again.connected()]).toEqual([
        'timed_out',
        error.url,
        'no answer',
        3,
        true,
    ]);
    expect(error.attempts).toBe(1);
});

test('a URL held as a secret text is shown without its secrets, in the URL and in the reason', () => {
    const token = '123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw';
    const url = SecretText.of('https://api.telegram.org/bot')
        .andSecret(Secret.of(token))
        .and('/getMe');
    const error = new HttpError('timed_out', url, `GET ${url.expose()} timed out`);
    expect(error.url).toBe('https://api.telegram.org/bot[REDACTED]/getMe');
    expect(error.message).not.toContain(token);
    expect(error.reason).toBe('GET https://api.telegram.org/bot[REDACTED]/getMe timed out');
    const nested = SecretText.of('https://a.example/')
        .andSecret(Secret.of('ab'))
        .and('/')
        .andSecret(Secret.of('abcd'))
        .andSecret(Secret.of(''));
    expect(new HttpError('broken', nested, 'abcd and ab').reason).toBe('[REDACTED] and [REDACTED]');
    // A secret is shown by no name, which would read as announcing the segment after it.
    const named = SecretText.of('https://api.example/v1/')
        .andSecret(Secret.named('API_TOKEN', 'abc123'))
        .and('/items');
    expect(new HttpError('broken', named, 'reset').url).toBe(
        'https://api.example/v1/[REDACTED]/items',
    );
});

test('an error that nothing answered is named as such', () => {
    expect(new HttpError('unconnected', SecretText.of('https://a.example/'), 'down').name).toBe(
        'HttpError',
    );
});

test('an error carries the id of what it says, and neither the URL nor the words', () => {
    expect(JSON.stringify(new HttpError('broken', 'https://api.example/', 'why').said)).toBe(
        '{"id":"http.unanswered.broken","arguments":{"url":null,"reason":null}}',
    );
});
