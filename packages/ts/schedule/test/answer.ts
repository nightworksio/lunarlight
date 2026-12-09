// What this package answers for a case of `vectors/schedule/`, as the Rust crate's
// `tests/vectors.rs` describes it. A case's kind is the directory its path begins with, `cron/`,
// `fires/` or `quiet/`, handed over as `kind`, and a case of any other is refused rather than
// answered as one it resembles. A refusal about a field names it beside its kind.

import { type Fields, type Vector, fields, list, text } from '../../tools/vectors.ts';
import { Cron, type Field, Quiet, Schedule, ScheduleError } from '../src/index.ts';

/** The vectors `all`, each with its kind, the first directory of its case, in its input. */
export function kinded(all: readonly Vector[]): Vector[] {
    return all.map((vector) => ({
        ...vector,
        input: { ...vector.input, kind: vector.path.split('/')[0] },
    }));
}

/** What a refusal names beside its kind: the field it is about, where it is about one. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof ScheduleError && error.field !== undefined
        ? { field: error.field }
        : {};
}

/** Every field, in the order the vectors name them. */
const NAMES: readonly Field[] = ['minute', 'hour', 'day', 'month', 'weekday'];

/** `at` as the vectors write a time: RFC 3339 in UTC, to the second. */
function written(at: Date): string {
    return at.toISOString().replace('.000Z', 'Z');
}

/** What this package answers for `input`. */
export function answer(input: Fields): unknown {
    switch (input['kind']) {
        case 'cron':
            return read(input);
        case 'fires':
            return fired(input);
        case 'quiet':
            return windowed(input);
        default:
            throw new TypeError(`${String(input['kind'])}/ is no kind of case this runner knows`);
    }
}

/** An expression's fields, each as its values. */
function read(input: Fields): unknown {
    fields(input, ['kind', 'text']);
    const cron = Cron.parse(text(input['text']));
    return {
        ...Object.fromEntries(NAMES.map((name) => [name, cron.values(name)])),
        either_day: cron.eitherDay(),
    };
}

/** The instants a schedule fires at. */
function fired(input: Fields): unknown {
    fields(input, ['kind', 'cron', 'zone', 'after', 'count']);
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

/** Whether a window holds each instant, and the stretch it is in or comes before. */
function windowed(input: Fields): unknown {
    fields(input, ['kind', 'window', 'zone', 'at']);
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
