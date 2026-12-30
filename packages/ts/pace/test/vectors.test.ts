import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThan(150);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', async () => {
    await expect(
        answer({ kind: 'again', sent: 0, answer: { status: 200 }, more: 1 }),
    ).rejects.toThrow('does not know how to answer more');
    await expect(answer({ kind: 'guess' })).rejects.toThrow('no kind of case guess');
    await expect(
        answer({ kind: 'again', sent: 0, answer: { unanswered: 'lost' } }),
    ).rejects.toThrow('no such kind of unanswered: lost');
    await expect(
        answer({ kind: 'outcome', hints: [{ path: [] }], answer: { status: 200 } }),
    ).rejects.toThrow('no such hint');
    await expect(answer({ kind: 'send', untimed: true, retry: {}, answers: [] })).rejects.toThrow(
        'a sender with no timer is given no retry',
    );
    await expect(
        answer({ kind: 'send', jitter: { percent: 101, draws: [] }, answers: [] }),
    ).rejects.toThrow('no such jitter');
    await expect(answer({ kind: 'allowance', most: 1, steps: [{}] })).rejects.toThrow(
        'a step does one thing',
    );
    await expect(answer({ kind: 'allowance', most: 1, steps: [{ release: 0 }] })).rejects.toThrow(
        'the step names a reservation that is out',
    );
    await expect(answer({ kind: 'paced', every_ms: 1000, steps: ['lost'] })).rejects.toThrow(
        'no such step: lost',
    );
    await expect(
        answer({ kind: 'paced', every_ms: 1000, requests: 0, steps: ['given_up'] }),
    ).rejects.toThrow('a request given up waits for its turn');
    await expect(answer({ kind: 'paced', every_ms: 1000, steps: ['given_up'] })).rejects.toThrow(
        'nothing was rejected',
    );
    await expect(
        answer({
            kind: 'failure',
            failure: { made: 'later', reason: 'down' },
            attempt: 1,
            most: 3,
            longest_ms: 1000,
        }),
    ).rejects.toThrow('no such failure: later');
});
