import { expect, test } from 'vitest';

import { HttpError, type Unanswered } from '../src/index.ts';

test('each way to go unanswered reads as a sentence', () => {
    const ways: Unanswered[] = ['refused', 'unconnected', 'broken', 'timed_out'];
    expect(ways.map((way) => new HttpError(way, 'https://api.example/', 'why').message)).toEqual([
        'https://api.example/ may not be reached: why',
        'https://api.example/ could not be reached: why',
        'https://api.example/ broke off before it answered: why',
        'https://api.example/ did not answer in time: why',
    ]);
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
