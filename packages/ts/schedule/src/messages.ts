// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. */
export function fieldMinute(): said.Message {
    return new said.Message('schedule.field.minute', 'the minute field');
}

/** A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. */
export function fieldHour(): said.Message {
    return new said.Message('schedule.field.hour', 'the hour field');
}

/** A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. It is the day of the month. */
export function fieldDay(): said.Message {
    return new said.Message('schedule.field.day', 'the day field');
}

/** A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. */
export function fieldMonth(): said.Message {
    return new said.Message('schedule.field.month', 'the month field');
}

/** A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. It is the day of the week. */
export function fieldWeekday(): said.Message {
    return new said.Message('schedule.field.weekday', 'the weekday field');
}

/** A schedule says when something runs. */
export function kindTooLong(limit: number | bigint): said.Message {
    return new said.Message('schedule.kind.too_long', `the text is longer than ${limit} bytes`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. */
export function kindFields(found: number | bigint): said.Message {
    const given = [
        said.publicly('found', said.whole(found)),
    ];
    if (String(found) === '1') {
        return new said.Message('schedule.kind.fields', `the expression has ${found} field where it needs five`, given);
    }
    return new said.Message('schedule.kind.fields', `the expression has ${found} fields where it needs five`, given);
}

/** A cron expression says when something runs, in five fields apart by spaces. A shortcut is a word that stands for one, and what starts with `@` stays as it is. */
export function kindShortcut(): said.Message {
    return new said.Message('schedule.kind.shortcut', 'the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually');
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. */
export function kindName(field: said.Message): said.Message {
    return new said.Message('schedule.kind.name', `${field.english} names a word where it needs a number`, [
        said.publicly('field', said.nested(field.said)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. The letters and signs stay as they are. */
export function kindSpecial(field: said.Message): said.Message {
    return new said.Message('schedule.kind.special', `${field.english} holds L, W, # or ?, which this cron does not read`, [
        said.publicly('field', said.nested(field.said)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. */
export function kindValue(field: said.Message): said.Message {
    return new said.Message('schedule.kind.value', `${field.english} holds a part that is no number, range or step`, [
        said.publicly('field', said.nested(field.said)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. */
export function kindOutOfBounds(field: said.Message, low: number | bigint, high: number | bigint): said.Message {
    return new said.Message('schedule.kind.out_of_bounds', `${field.english} holds a number outside ${low} to ${high}`, [
        said.publicly('field', said.nested(field.said)),
        said.publicly('low', said.whole(low)),
        said.publicly('high', said.whole(high)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. */
export function kindBackwards(field: said.Message): said.Message {
    return new said.Message('schedule.kind.backwards', `${field.english} holds a range that starts after it ends`, [
        said.publicly('field', said.nested(field.said)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. A step says that only one in so many counts. */
export function kindStep(field: said.Message, high: number | bigint): said.Message {
    return new said.Message('schedule.kind.step', `${field.english} holds a step that is not 1 to ${high}, or one after a single number`, [
        said.publicly('field', said.nested(field.said)),
        said.publicly('high', said.whole(high)),
    ]);
}

/** A cron expression says when something runs, in five fields apart by spaces. */
export function kindNever(): said.Message {
    return new said.Message('schedule.kind.never', 'the expression names only days its months never have');
}

/** Quiet hours are a part of the day in which nothing is sent. */
export function kindWindow(): said.Message {
    return new said.Message('schedule.kind.window', 'the window is not two times of day joined by -');
}

/** Quiet hours are a part of the day in which nothing is sent. */
export function kindTime(): said.Message {
    return new said.Message('schedule.kind.time', 'the window holds an hour past 23 or a minute past 59');
}

/** Quiet hours are a part of the day in which nothing is sent. */
export function kindNoWidth(): said.Message {
    return new said.Message('schedule.kind.no_width', 'the window starts and ends at the same minute');
}

/** Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone. */
export function kindDays(): said.Message {
    return new said.Message('schedule.kind.days', 'the days are not names of days joined by , and -');
}

/** Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone. */
export function kindAlways(): said.Message {
    return new said.Message('schedule.kind.always', 'the window holds every minute of the week');
}

/** An interval says how often something runs. */
export function kindInterval(most: number | bigint): said.Message {
    return new said.Message('schedule.kind.interval', `the interval is not 1 to ${most} minutes`, [
        said.publicly('most', said.whole(most)),
    ]);
}
