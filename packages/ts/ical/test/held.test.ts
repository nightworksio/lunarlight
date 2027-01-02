// The firings held while an alarm's repeats are looked at: which are kept once as many are held as
// are answered, and how many instants are worked out before the looking ends.
import { expect, test } from 'vitest';

import { Found } from '../src/fired.ts';
import { type Alarm, Calendar, type Event, MOST_FIRINGS, Window } from '../src/index.ts';
import { UTC } from '../src/zone.ts';

const FROM = Date.parse('2026-12-24T00:00:00Z') / 1000;
const DAY = 86_400;

/** The firings from `FROM` up to a year later, none yet. */
function none(): Found {
    return new Found(new Window(new Date(FROM * 1000), new Date((FROM + 365 * DAY) * 1000)));
}

/** An event and its alarm, which repeats as `lines` say. */
function alarmed(...lines: string[]): [Event, Alarm] {
    const [event] = Calendar.read(
        [
            'BEGIN:VCALENDAR',
            'BEGIN:VEVENT',
            'UID:a',
            'DTSTART:20261224T090000Z',
            'BEGIN:VALARM',
            'ACTION:AUDIO',
            'TRIGGER:PT0S',
            ...lines,
            'END:VALARM',
            'END:VEVENT',
            'END:VCALENDAR',
            '',
        ].join('\r\n'),
    )
        .events()
        .strict();
    const alarm = event?.alarms()[0];
    if (event === undefined || alarm === undefined) {
        throw new Error('the event holds no alarm');
    }
    return [event, alarm];
}

/** `found` with the firings of an alarm first at `first`, and how many instants that worked out. */
function looked(found: Found, first: number, ...lines: string[]): number {
    const [event, alarm] = alarmed(...lines);
    const before = found.tried;
    found.repeats(event, undefined, [0, alarm], first, UTC);
    return found.tried - before;
}

/** As many firings as are held at the most, a minute apart from `FROM` on. */
function full(): Found {
    const found = none();
    looked(found, FROM, `REPEAT:${MOST_FIRINGS}`, 'DURATION:PT1M');
    return found;
}

const seconds = (found: Found): number[] => found.fired.map(({ at }) => at.getTime() / 1000 - FROM);

test('a firing found among the earliest takes the place of the latest', () => {
    const found = full();
    const latest = MOST_FIRINGS * 60;
    expect([seconds(found).length, seconds(found).at(-1)]).toEqual([MOST_FIRINGS + 1, latest]);
    // Past the second that is held, and before the latest.
    looked(found, FROM + 90);
    looked(found, FROM + latest - 30);
    const held = seconds(found);
    expect(held.slice(0, 4)).toEqual([0, 60, 90, 120]);
    expect([held.length, ...held.slice(-2)]).toEqual([
        MOST_FIRINGS + 1,
        latest - 60 - 60,
        latest - 60,
    ]);
});

test('repeats at one instant before the window are all of them passed by one', () => {
    const found = none();
    expect(looked(found, FROM - 1, 'REPEAT:5', 'DURATION:PT0S')).toBe(1);
    // Those that are apart are looked at from the one in the window.
    expect(looked(found, FROM - 1, 'REPEAT:5', 'DURATION:P1D')).toBe(6);
    expect(seconds(found)).toEqual([1, 2, 3, 4, 5].map((days) => days * DAY - 1));
});

test('once one is let go as later than every one held, the rest are where they can be no earlier', () => {
    const found = full();
    const late = FROM + MOST_FIRINGS * 60 + 30;
    expect(looked(found, late, 'REPEAT:5', 'DURATION:PT1H')).toBe(1);
    // A day on a clock is no length of seconds, so each is looked at.
    expect(looked(found, late, 'REPEAT:5', 'DURATION:P1D')).toBe(6);
    expect(seconds(found)).toHaveLength(MOST_FIRINGS + 1);
});
