import { expect, test, vi } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { StoppedClock, StoppedTimer, systemClock, systemTimer, wholeSecond } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('the host tells the time', () => {
    const before = Date.now();
    const now = systemClock.now().getTime();
    expect(now).toBeGreaterThanOrEqual(before);
    expect(now).toBeLessThanOrEqual(Date.now());
});

test('a stopped clock tells the time it was set to and stands still', () => {
    const clock = new StoppedClock(new Date('2027-01-15T08:00:00.750Z'));
    expect(clock.now().toISOString()).toBe('2027-01-15T08:00:00.750Z');
    expect(clock.now()).toEqual(clock.now());
    clock.set(new Date('2000-02-29T12:00:00Z'));
    expect(clock.now().toISOString()).toBe('2000-02-29T12:00:00.000Z');
});

test('each answer is a date of its own', () => {
    const clock = new StoppedClock(new Date(0));
    clock.now().setTime(1000);
    expect(clock.now().getTime()).toBe(0);
});

test('it is moved forwards and back by milliseconds', () => {
    const clock = new StoppedClock(new Date('2027-01-15T08:00:00.999Z'));
    clock.advance(2);
    expect(clock.now().toISOString()).toBe('2027-01-15T08:00:01.001Z');
    clock.advance(-1002);
    expect(clock.now().toISOString()).toBe('2027-01-15T07:59:59.999Z');
});

test('a stopped clock tells no time a Date cannot hold', () => {
    expect(() => new StoppedClock(new Date(Number.NaN))).toThrow(RangeError);
    const clock = new StoppedClock(new Date(0));
    expect(() => {
        clock.set(new Date('not a date'));
    }).toThrow(RangeError);
    expect(() => {
        clock.advance(Number.NaN);
    }).toThrow(new RangeError('no clock tells NaN milliseconds since 1970'));
    expect(() => {
        clock.advance(8.64e15 + 1);
    }).toThrow(RangeError);
    expect(clock.now().getTime()).toBe(0);
    clock.advance(8.64e15);
    expect(clock.now().getTime()).toBe(8.64e15);
});

test('what runs inside workerd is answered here too', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});

test('the host waits as long as it is asked, and a wait of less than none at once', async () => {
    const before = performance.now();
    await systemTimer.sleep(30);
    expect(performance.now() - before).toBeGreaterThanOrEqual(25);
    const now = performance.now();
    await systemTimer.sleep(-1000);
    expect(performance.now() - now).toBeLessThan(500);
});

test('the host waits a wait longer than setTimeout takes in turns', async () => {
    vi.useFakeTimers();
    try {
        const longest = 2 ** 31 - 1;
        let waited = false;
        const waiting = systemTimer.sleep(longest + 10).then(() => {
            waited = true;
        });
        await vi.advanceTimersByTimeAsync(longest);
        expect(waited).toBe(false);
        await vi.advanceTimersByTimeAsync(10);
        expect(waited).toBe(true);
        await waiting;
    } finally {
        vi.useRealTimers();
    }
});

test('a stopped timer moves its clock on by each wait, and keeps them', async () => {
    const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
    const timer = new StoppedTimer(clock);
    await timer.sleep(1500);
    await timer.sleep(-40);
    await timer.sleep(0.5);
    expect(clock.now().toISOString()).toBe('2027-01-15T08:00:01.500Z');
    const waits = timer.waits();
    expect(waits).toEqual([1500, -40, 0.5]);
    waits.push(9);
    expect(timer.waits()).toEqual([1500, -40, 0.5]);
});

test('an instant is in the whole second before it, on either side of 1970', () => {
    expect([-1500, -500, -1, 0, 1, 999, 1000, 1_800_000_000_500].map(wholeSecond)).toEqual([
        -2, -1, -1, 0, 0, 0, 1, 1_800_000_000,
    ]);
});
