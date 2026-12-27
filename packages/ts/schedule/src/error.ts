// Why a text is not a schedule or a quiet window.

import { numbered } from '@nightworksio/lunarlight-bytes';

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

/**
 * What each reason means, naming the field it is about, with the field's bounds, and for `fields`
 * how many an expression has.
 */
const SAYS: Readonly<
    Record<Reason, (field: string, low: number, high: number, found: number) => string>
> = {
    too_long: () => 'the text is longer than 1024 bytes',
    fields: (_, __, ___, found) =>
        `the expression has ${numbered(found, 'field', 'fields')} where it needs five`,
    shortcut: () => 'the shortcut is none of @hourly, @daily, @weekly and @monthly',
    name: (field) => `the ${field} field names a word where it needs a number`,
    special: (field) => `the ${field} field holds L, W, # or ?, which this cron does not read`,
    value: (field) => `the ${field} field holds a part that is no number, range or step`,
    out_of_bounds: (field, low, high) =>
        `the ${field} field holds a number outside ${low} to ${high}`,
    backwards: (field) => `the ${field} field holds a range that starts after it ends`,
    step: (field, _, high) => `the ${field} field holds a step that is not 1 to ${high}`,
    never: () => 'the expression names only days its months never have',
    window: () => 'the window is not two times of day joined by -',
    time: () => 'the window holds an hour past 23 or a minute past 59',
    no_width: () => 'the window starts and ends at the same minute',
    days: () => 'the days are not names of days joined by , and -',
    always: () => 'the window holds every minute of the week',
    interval: () => 'the interval is not 1 to 525600 minutes',
};

/**
 * Why a text is not a schedule or a quiet window. It holds the reason and the field it is about,
 * and nothing of the text, so it may be printed.
 */
export class ScheduleError extends Error {
    override readonly name = 'ScheduleError';
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /** The field it is about, where it is about one. */
    readonly field: Field | undefined;

    /** @internal `found` is how many fields an expression has, which `fields` says. */
    constructor(kind: Reason, field?: Field, found = 0) {
        const [low, high] = field === undefined ? [0, 0] : BOUNDS[field];
        // A reason about no field names none, so the name it is given is never written.
        super(SAYS[kind](String(field), low, high, found));
        this.kind = kind;
        this.field = field;
    }
}
