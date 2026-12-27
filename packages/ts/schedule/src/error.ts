// Why a text is not a schedule or a quiet window.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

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
 * What each reason says, of what the field it is about is called, the field's bounds, and for
 * `fields` how many an expression has.
 */
const SAID: Readonly<
    Record<Reason, (field: Message, low: number, high: number, found: number) => Message>
> = {
    too_long: () => messages.kindTooLong(MOST_BYTES),
    fields: (_, __, ___, found) => messages.kindFields(found),
    shortcut: messages.kindShortcut,
    name: messages.kindName,
    special: messages.kindSpecial,
    value: messages.kindValue,
    out_of_bounds: messages.kindOutOfBounds,
    backwards: messages.kindBackwards,
    step: (field, _, high) => messages.kindStep(field, high),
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
export class ScheduleError extends Error implements Says {
    override readonly name = 'ScheduleError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /** The field it is about, where it is about one. */
    readonly field: Field | undefined;

    /** @internal `found` is how many fields an expression has, which `fields` says. */
    constructor(kind: Reason, field?: Field, found = 0) {
        const about = field ?? 'minute';
        const [low, high] = BOUNDS[about];
        // A reason about no field names none, so the one it is given is never written.
        const message = SAID[kind](CALLED[about](), low, high, found);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.field = field;
    }
}
