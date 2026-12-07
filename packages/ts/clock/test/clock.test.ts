import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { StoppedClock, systemClock } from '../src/index.ts';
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

test('what runs inside workerd is answered here too', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});
