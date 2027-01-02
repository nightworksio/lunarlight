// Repeats of an alarm before the window are counted past and not walked, where their length is
// exact: each instant a repeat is compared at is counted here.
import { expect, test, vi } from 'vitest';

import type * as bytes from '@nightworksio/lunarlight-shared';

const compared = vi.hoisted(() => ({ times: 0 }));

vi.mock(import('@nightworksio/lunarlight-shared'), async (original): Promise<typeof bytes> => {
    const real = await original();
    return {
        ...real,
        nanosAt: (at) => {
            compared.times++;
            return real.nanosAt(at);
        },
    };
});

const { Calendar, Window } = await import('../src/index.ts');

test('repeats of seconds before the window are counted past, not walked', () => {
    const calendar = Calendar.read(
        [
            'BEGIN:VCALENDAR',
            'BEGIN:VEVENT',
            'UID:a',
            'DTSTART:20261224T090000Z',
            'BEGIN:VALARM',
            'ACTION:AUDIO',
            'TRIGGER:-P100D',
            'REPEAT:4294967295',
            'DURATION:PT1S',
            'END:VALARM',
            'END:VEVENT',
            'END:VCALENDAR',
            '',
        ].join('\r\n'),
    );
    const window = new Window(new Date('2026-12-24T00:00:00Z'), new Date('2026-12-24T00:00:02Z'));
    compared.times = 0;
    const fired = calendar.alarms(window, () => undefined).fired.map((each) => each.repeat);
    expect(fired).toEqual([8_607_600, 8_607_601]);
    // Three days of seconds walked past would be compared hundreds of thousands of times.
    expect(compared.times).toBeLessThan(100);
    // Each that fired was compared.
    expect(compared.times).toBeGreaterThanOrEqual(fired.length);
});
