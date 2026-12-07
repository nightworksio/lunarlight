// What this package answers for a vector of `vectors/backoff/`, whose shapes are written at the
// head of `crates/lunarlight-backoff/tests/vectors.rs`. The kind of a case is its first directory,
// which `cases.ts` hands over as `kind`.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { Backoff, Jitter, share } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'wait': {
            const { first_ms, longest_ms, jitter, failures, draw } = fields(rest, [
                'first_ms',
                'longest_ms',
                'jitter',
                'failures',
                'draw',
            ]);
            const backoff = new Backoff(number(first_ms), number(longest_ms), jitter === true);
            const drawn = draw === null ? undefined : number(draw);
            return { wait_ms: backoff.wait(number(failures), drawn) };
        }
        case 'jitter': {
            const { wait_ms, percent, draw } = fields(rest, ['wait_ms', 'percent', 'draw']);
            const jitter = Jitter.percent(number(percent));
            if (jitter === undefined) {
                throw new OutOfRange();
            }
            return { wait_ms: jitter.spread(number(wait_ms), number(draw)) };
        }
        case 'share': {
            const { whole_ms, draw } = fields(rest, ['whole_ms', 'draw']);
            return { wait_ms: share(number(whole_ms), number(draw)) };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** A share above all of a wait, which Rust's `Jitter::percent` answers with none. */
class OutOfRange extends Error {
    readonly kind = 'out_of_range';
}

/** `value` as a number. */
function number(value: unknown): number {
    if (typeof value !== 'number') {
        throw new TypeError(`${JSON.stringify(value)} is no number`);
    }
    return value;
}
