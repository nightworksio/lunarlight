// What this package answers for a case, here and inside workerd: the times a stopped clock tells
// as it is set and moved, and whether the host's clock tells a time.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { StoppedClock, systemClock } from '../src/index.ts';

/**
 * The time a clock stopped `at` tells after each of the `steps`, each a number of milliseconds to
 * move it by or a time to set it to, and whether the host's clock tells a time that is a number.
 */
export function answer(input: Fields): unknown {
    const { at, steps } = fields(input, ['at', 'steps']);
    const clock = new StoppedClock(new Date(text(at)));
    const told = [clock.now().toISOString()];
    for (const step of list(steps)) {
        if (typeof step === 'number') {
            clock.advance(step);
        } else {
            clock.set(new Date(text(step)));
        }
        told.push(clock.now().toISOString());
    }
    return { told, host: Number.isFinite(systemClock.now().getTime()) };
}
