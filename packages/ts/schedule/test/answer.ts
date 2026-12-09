// What this package answers for a case of `vectors/schedule/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes it.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { Cron, type Field, Quiet, Schedule } from '../src/index.ts';

/** Every field, in the order the vectors name them. */
const NAMES: readonly Field[] = ['minute', 'hour', 'day', 'month', 'weekday'];

/** `at` as the vectors write a time: RFC 3339 in UTC, to the second. */
function written(at: Date): string {
    return at.toISOString().replace('.000Z', 'Z');
}

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    if ('text' in input) {
        fields(input, ['text']);
        const cron = Cron.parse(text(input['text']));
        return {
            ...Object.fromEntries(NAMES.map((name) => [name, cron.values(name)])),
            either_day: cron.eitherDay(),
        };
    }
    if ('cron' in input) {
        fields(input, ['cron', 'zone', 'after', 'count']);
        const schedule = new Schedule(Cron.parse(text(input['cron'])), text(input['zone']));
        const times: string[] = [];
        for (const at of schedule.fires(new Date(text(input['after'])))) {
            if (times.length === input['count']) {
                break;
            }
            times.push(written(at));
        }
        return times;
    }
    fields(input, ['window', 'zone', 'at']);
    const instants = list(input['at']).map((at) => new Date(text(at)));
    const window = Quiet.parse(text(input['window']), text(input['zone']));
    return instants.map((at) => {
        const stretch = window.stretch(at);
        if (stretch === undefined) {
            throw new TypeError(`${written(at)} has no stretch`);
        }
        if (stretch.holds(at) !== window.holds(at)) {
            throw new TypeError(
                `${written(at)} is held by its stretch and not by its window, or the reverse`,
            );
        }
        return {
            holds: stretch.holds(at),
            start: written(stretch.start),
            end: written(stretch.end),
        };
    });
}
