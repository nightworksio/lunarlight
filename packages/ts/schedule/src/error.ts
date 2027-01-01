// Why a text is not a schedule or a quiet window.

import { KindedError, type Message, refused } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** A field of a cron expression, by where it stands, under the name it has in every language. */
export type Field = 'minute' | 'hour' | 'day' | 'month' | 'weekday';

/** Each field's least and most value. */
export const BOUNDS: Readonly<Record<Field, readonly [number, number]>> = {
    minute: [0, 59],
    hour: [0, 23],
    day: [1, 31],
    month: [1, 12],
    weekday: [0, 7],
};

/**
 * The largest step each field takes: how many minutes an hour has and hours a day, and the most value
 * of any other field. A step that long names the first value alone, as every cron reads it, so 60
 * minutes are once an hour and 24 hours once a day; a longer one is meant to say something else.
 */
export const MOST_STEPS: Readonly<Record<Field, number>> = {
    minute: 60,
    hour: 24,
    day: 31,
    month: 12,
    weekday: 7,
};

/**
 * Why a text is not a schedule or a quiet window, by the name it has in every language:
 * `too_long`, `fields`, `shortcut`, `name`, `special`, `value`, `out_of_bounds`, `backwards`,
 * `step` and `never` for an expression, `window`, `time`, `no_width` and `too_long` for a window, and
 * those and `days` and `always` for a weekly window, and `interval` for an interval.
 */
export type Reason =
    | 'too_long'
    | 'fields'
    | 'shortcut'
    | 'name'
    | 'special'
    | 'value'
    | 'out_of_bounds'
    | 'backwards'
    | 'step'
    | 'never'
    | 'window'
    | 'time'
    | 'no_width'
    | 'days'
    | 'always'
    | 'interval';

/** The most bytes an expression may have, as UTF-8. */
export const MOST_BYTES = 1024;

/** The most minutes between two instants of an interval: those of 365 days. */
export const MOST_MINUTES = 525_600;

/** What each field is called. */
const CALLED: Readonly<Record<Field, () => Message>> = {
    minute: messages.fieldMinute,
    hour: messages.fieldHour,
    day: messages.fieldDay,
    month: messages.fieldMonth,
    weekday: messages.fieldWeekday,
};

/**
 * What each reason says, of what the field it is about is called, the field's bounds, for `fields`
 * how many an expression has, and the largest step the field takes.
 */
const SAID: Readonly<
    Record<
        Reason,
        (field: Message, low: number, high: number, found: number, step: number) => Message
    >
> = {
    too_long: () => refused.textTooLong(MOST_BYTES),
    fields: (_, __, ___, found) => messages.kindFields(found),
    shortcut: messages.kindShortcut,
    name: messages.kindName,
    special: messages.kindSpecial,
    value: messages.kindValue,
    out_of_bounds: messages.kindOutOfBounds,
    backwards: messages.kindBackwards,
    step: (field, _, __, ___, step) => messages.kindStep(field, step),
    never: messages.kindNever,
    window: messages.kindWindow,
    time: messages.kindTime,
    no_width: messages.kindNoWidth,
    days: messages.kindDays,
    always: messages.kindAlways,
    interval: () => messages.kindInterval(MOST_MINUTES),
};

/**
 * Why a text is not a schedule or a quiet window. It holds the reason and the field it is about,
 * and nothing of the text, so it may be printed.
 */
export class ScheduleError extends KindedError<Reason> {
    override readonly name = 'ScheduleError';
    /** The field it is about, where it is about one. */
    readonly field: Field | undefined;

    /** @internal `found` is how many fields an expression has, which `fields` says. */
    constructor(kind: Reason, field?: Field, found = 0) {
        const about = field ?? 'minute';
        const [low, high] = BOUNDS[about];
        // A reason about no field names none, so the one it is given is never written.
        const message = SAID[kind](CALLED[about](), low, high, found, MOST_STEPS[about]);
        super(kind, message);
        this.field = field;
    }
}
