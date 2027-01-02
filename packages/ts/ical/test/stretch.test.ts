// The offset a clock is read with where the changes of a zone are closer together than they move its
// clocks, so that the stretches they make start in another order than the changes came.
import { expect, test } from 'vitest';

import { Calendar } from '../src/index.ts';
import { Budget } from '../src/walk.ts';
import { Heap, Zones } from '../src/zone.ts';

const START = Date.UTC(2026, 0, 1) / 1000;
const HOUR = 3600;

const offset = (hours: number): string =>
    `${hours < 0 ? '-' : '+'}${String(Math.abs(hours)).padStart(2, '0')}00`;

/**
 * What reads a wall clock, in hours from the start of 2026, of a zone that changes at each of
 * `changes`, an hour of UTC from then, `from` an offset `to` another: the hour of UTC it is.
 */
function read(...changes: readonly (readonly [at: number, from: number, to: number])[]) {
    const parts = changes.flatMap(([at, from, to]) => [
        'BEGIN:STANDARD',
        `DTSTART:${new Date((START + (at + from) * HOUR) * 1000).toISOString().slice(0, 19).replaceAll(/[-:]/gu, '')}`,
        `TZOFFSETFROM:${offset(from)}`,
        `TZOFFSETTO:${offset(to)}`,
        'END:STANDARD',
    ]);
    const lines = ['BEGIN:VCALENDAR', 'BEGIN:VTIMEZONE', 'TZID:Here', ...parts];
    const calendar = Calendar.read([...lines, 'END:VTIMEZONE', 'END:VCALENDAR', ''].join('\r\n'));
    const zone = new Zones(calendar.component(), () => undefined, 0, 30_000).get(
        'Here',
        new Budget(),
    );
    return (wall: number): number => (Number(zone?.instant(START + wall * HOUR)) - START) / HOUR;
}

test('a stretch is taken in where it starts, though the change before it starts one later', () => {
    // Ten hours ahead from 0 to 1, so clocks of 10 to 11, and then an hour ahead, from 2 on.
    const at = read([0, 0, 10], [1, 10, 1]);
    expect([-1, 1, 2, 5, 9].map(at)).toEqual([-1, 1, 1, 4, 8]);
    // A clock of both is at the first instant, and one past the first stretch in the second.
    expect([10, 10.5, 11, 12].map(at)).toEqual([0, 0.5, 10, 11]);
});

test('a clock no offset holds for is read with the one before the change that skips it', () => {
    const at = read([0, 0, 1], [100, 1, 3]);
    expect([0.5, 1, 50].map(at)).toEqual([0.5, 0, 49]);
    expect([101, 102, 103].map(at)).toEqual([100, 101, 100]);
    // Skipped by two, as the first is taken back by half: the first of them says.
    const both = read([0, 0, 5], [1, 5, -5], [2, -5, 9]);
    expect(both(4)).toBe(4);
});

test('of two of one rank in a heap the first put in stays on top', () => {
    const heap = new Heap<readonly [number, string]>(([rank]) => rank);
    for (const each of [
        [2, 'a'],
        [1, 'b'],
        [1, 'c'],
        [2, 'd'],
    ] as const) {
        heap.push(each);
    }
    expect(heap.peek()).toEqual([1, 'b']);
});
