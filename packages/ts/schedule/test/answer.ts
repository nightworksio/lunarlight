// What this package answers for a case of `vectors/schedule/`, as the Rust crate's
// `tests/vectors.rs` describes it. A case's kind is the directory its path begins with, `cron/`,
// `fires/`, `interval/`, `quiet/`, `weekly/` or `instant/`, which `cases.ts` hands over as `kind`, and a case of any other
// is refused rather than answered as one it resembles. A refusal about a field names it beside its
// kind.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    Cron,
    type Field,
    type Gap,
    Interval,
    Quiet,
    Schedule,
    ScheduleError,
    type Stretch,
    Weekly,
    instant,
} from '../src/index.ts';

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
        case 'interval':
            return every(input);
        case 'quiet':
            return windowed(input);
        case 'weekly':
            return weekly(input);
        case 'instant':
            return placed(input);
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
    return first(input, schedule);
}

/** The instants of an interval. */
function every(input: Fields): unknown {
    fields(input, ['kind', 'minutes', 'after', 'count']);
    return first(input, new Interval(Number(input['minutes'])));
}

/** The first `count` instants `firing` names after `after`. */
function first(input: Fields, firing: Interval | Schedule): string[] {
    const times: string[] = [];
    for (const at of firing.fires(new Date(text(input['after'])))) {
        if (times.length === input['count']) {
            break;
        }
        times.push(written(at));
    }
    return times;
}

/** A window's answers to `stretch` and `holds`, which a quiet and a weekly window both give. */
interface Window {
    stretch(after: Date): Stretch | undefined;
    holds(moment: Date): boolean;
}

/** Whether a window holds each instant, and the stretch it is in or comes before. */
function windowed(input: Fields): unknown {
    fields(input, ['kind', 'window', 'zone', 'at']);
    return stretches(Quiet.parse(text(input['window']), text(input['zone'])), input['at']);
}

/** A weekly window as it is written back, and its answer for each instant as a quiet one's. */
function weekly(input: Fields): unknown {
    fields(input, ['kind', 'window', 'zone', 'at']);
    const window = Weekly.parse(text(input['window']), text(input['zone']));
    return { written: window.toString(), stretches: stretches(window, input['at']) };
}

/** For each instant of `at`, whether `window` holds it, and the stretch it is in or comes before. */
function stretches(window: Window, at: unknown): unknown {
    const instants = list(at).map((moment) => new Date(text(moment)));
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

/** The instant a wall clock stands for in a zone, or nothing past what `jiff` holds. */
function placed(input: Fields): unknown {
    fields(input, ['kind', 'zone', 'wall', 'gap']);
    const part = /^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)$/.exec(text(input['wall']));
    if (part === null) {
        throw new TypeError(`${text(input['wall'])} is no wall clock`);
    }
    const [year, month, day, hour, minute, second] = part.slice(1).map(Number);
    const gap = text(input['gap']);
    if (gap !== 'jump' && gap !== 'shift') {
        throw new TypeError(`${gap} is no gap`);
    }
    const at = instant(
        text(input['zone']),
        {
            year: year ?? 0,
            month: month ?? 0,
            day: day ?? 0,
            hour: hour ?? 0,
            minute: minute ?? 0,
            second: second ?? 0,
        },
        gap satisfies Gap,
    );
    return at === undefined ? null : written(new Date(at * 1000));
}
