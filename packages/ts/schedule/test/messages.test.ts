// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.fieldMinute(), 'the minute field', 'schedule.field.minute', {}],
    [messages.fieldHour(), 'the hour field', 'schedule.field.hour', {}],
    [messages.fieldDay(), 'the day field', 'schedule.field.day', {}],
    [messages.fieldMonth(), 'the month field', 'schedule.field.month', {}],
    [messages.fieldWeekday(), 'the weekday field', 'schedule.field.weekday', {}],
    [
        messages.kindTooLong(2),
        'the text is longer than 2 bytes',
        'schedule.kind.too_long',
        { limit: 2 },
    ],
    [
        messages.kindFields(1),
        'the expression has 1 field where it needs five',
        'schedule.kind.fields',
        { found: 1 },
    ],
    [
        messages.kindFields(2),
        'the expression has 2 fields where it needs five',
        'schedule.kind.fields',
        { found: 2 },
    ],
    [
        messages.kindShortcut(),
        'the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually',
        'schedule.kind.shortcut',
        {},
    ],
    [
        messages.kindName(within),
        'within names a word where it needs a number',
        'schedule.kind.name',
        { field: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.kindSpecial(within),
        'within holds L, W, # or ?, which this cron does not read',
        'schedule.kind.special',
        { field: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.kindValue(within),
        'within holds a part that is no number, range or step',
        'schedule.kind.value',
        { field: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.kindOutOfBounds(within, 2, 3),
        'within holds a number outside 2 to 3',
        'schedule.kind.out_of_bounds',
        { field: { id: 'acme.within', arguments: {} }, low: 2, high: 3 },
    ],
    [
        messages.kindBackwards(within),
        'within holds a range that starts after it ends',
        'schedule.kind.backwards',
        { field: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.kindStep(within, 2),
        'within holds a step that is not 1 to 2, or one after a single number',
        'schedule.kind.step',
        { field: { id: 'acme.within', arguments: {} }, high: 2 },
    ],
    [
        messages.kindNever(),
        'the expression names only days its months never have',
        'schedule.kind.never',
        {},
    ],
    [
        messages.kindWindow(),
        'the window is not two times of day joined by -',
        'schedule.kind.window',
        {},
    ],
    [
        messages.kindTime(),
        'the window holds an hour past 23 or a minute past 59',
        'schedule.kind.time',
        {},
    ],
    [
        messages.kindNoWidth(),
        'the window starts and ends at the same minute',
        'schedule.kind.no_width',
        {},
    ],
    [
        messages.kindDays(),
        'the days are not names of days joined by , and -',
        'schedule.kind.days',
        {},
    ],
    [
        messages.kindAlways(),
        'the window holds every minute of the week',
        'schedule.kind.always',
        {},
    ],
    [
        messages.kindInterval(2),
        'the interval is not 1 to 2 minutes',
        'schedule.kind.interval',
        { most: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
