import { inspect } from 'node:util';

import { LATEST_TIMESTAMP_MILLIS } from '@nightworksio/lunarlight-bytes';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Learned, Redactor, RuleError } from '../src/index.ts';

const SECRET = 'hunter2hunter2';

test('what is learned is removed by the redactor it hands out, made once until it changes', () => {
    const learned = new Learned(8);
    const before = learned.redactor();
    expect(learned.redactor()).toBe(before);
    learned.keep(new Secret(SECRET, 'PASSWORD'));
    const after = learned.redactor();
    expect(after).not.toBe(before);
    expect(after).toBeInstanceOf(Redactor);
    expect(after.text(`a ${SECRET}`)).toBe('a [REDACTED]');
    learned.keep(new Secret(SECRET));
    expect(learned.redactor()).toBe(after);
    learned.spelled();
    expect(learned.redactor()).not.toBe(after);
    expect(learned.redactor().text(btoa(SECRET))).toBe('[REDACTED]');
});

test('a gate holds what is learned', () => {
    const learned = new Learned(8);
    learned.keep(new Secret(SECRET));
    learned.keep(new Secret('short'));
    expect(learned.gate().finds(`a ${SECRET}`)).toBe(true);
    expect(learned.gate().finds('a short one')).toBe(false);
});

test('nothing about it shows a value', () => {
    const learned = new Learned(8);
    learned.keep(new Secret(SECRET));
    expect(inspect(learned, { showHidden: true, depth: 9 })).not.toContain(SECRET);
    expect(JSON.stringify(learned)).not.toContain(SECRET);
});

test('a count is a whole number above 0', () => {
    for (const count of [0, -1, 1.5, Number.NaN]) {
        expect(() => new Learned(count)).toThrow(RangeError);
        expect(() => new Learned(1).crowdedPast(count)).toThrow(RangeError);
    }
    expect(() => new Learned(1).crowdedPast(1)).not.toThrow();
    expect(() => new Learned(0)).toThrow(
        'the shortest value is a whole number above 0, and 0 is none',
    );
    expect(() => new Learned(1).crowdedPast(1.5)).toThrow(
        'how many are many is a whole number above 0, and 1.5 is none',
    );
});

test('rules no redactor is made of are refused when a redactor is asked for', () => {
    const learned = new Learned(8, { marker: '' });
    expect(() => learned.redactor()).toThrow(RuleError);
});

test('a time past the last there is holds a value for as long as the process runs', () => {
    const clock = new StoppedClock(new Date('9999-12-30T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(10 * 24 * 60 * 60);
    learned.keepUntil(new Secret(SECRET), clock.now());
    learned.keepUntil(new Secret('another value'), new Date(Number.NaN));
    clock.set(new Date('+100000-01-01T00:00:00Z'));
    expect(learned.redactor().text(`${SECRET} another value`)).toBe('[REDACTED] [REDACTED]');
});

test('a time that ends at the last there is holds a value to it, and a clock past it lets go', () => {
    const clock = new StoppedClock(new Date(LATEST_TIMESTAMP_MILLIS - 1000));
    const learned = new Learned(8).timed(clock).margin(1);
    learned.keepUntil(new Secret(SECRET), new Date(LATEST_TIMESTAMP_MILLIS - 1000));
    clock.set(new Date(LATEST_TIMESTAMP_MILLIS + 1));
    expect(learned.redactor().text(SECRET)).toBe(SECRET);
});

test('a time before the first there is holds a value for as long as the process runs', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(1);
    // A second before the first time there is, and a second's margin, end at that very time.
    learned.keepUntil(new Secret('another value'), new Date(-377_705_023_202_000));
    learned.keepUntil(new Secret(SECRET), new Date(-377_705_023_202_001));
    expect(learned.redactor().text(`${SECRET} another value`)).toBe('[REDACTED] another value');
});

test('a value past its time is let go, and counts toward no crowd', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).retained(1).crowdedPast(1);
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET)));
    learned.keep(new Secret('another value'));
    learned.keepUntil(new Secret('a third value'), new Date('1970-01-01T00:00:00Z'));
    expect(learned.crowded()).toBe(3);
    expect(learned.crowded()).toBeUndefined();
    clock.set(new Date('1970-01-01T00:00:01Z'));
    expect(learned.redactor().text(SECRET)).toBe('[REDACTED]');
    clock.set(new Date('1970-01-01T00:20:00Z'));
    expect(learned.redactor().text(`${SECRET} a third value`)).toBe(`${SECRET} a third value`);
    expect(learned.crowded()).toBeUndefined();
});

test('each line of a value is held, as Rust reads its lines', () => {
    const learned = new Learned(1);
    learned.keep(new Secret('first\r\nsecond\rthird\n'));
    expect(learned.redactor().text('first|second\rthird|x')).toBe('[REDACTED]|[REDACTED]|x');
});

test('a secret that carries its expiry is held a margin past it, kept or sent', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    const expires = new Date('1970-01-01T01:00:00Z');
    learned.keep(new Secret(`${SECRET}\nsecond line`, 'KEY').withExpires(expires));
    const minted = new Secret('minted value', 'minted').withExpires(expires);
    learned.sent(SecretText.of('Bearer ').andSecret(minted));
    clock.set(new Date('1970-01-01T00:50:00Z'));
    learned.sent(SecretText.of('Bearer ').andSecret(minted));
    clock.set(new Date('1970-01-01T01:10:00Z'));
    expect(learned.redactor().text(`${SECRET} second line minted value`)).toBe(
        '[REDACTED] [REDACTED] [REDACTED]',
    );
    clock.set(new Date('1970-01-01T01:10:01Z'));
    expect(learned.redactor().text(`${SECRET} second line minted value`)).toBe(
        `${SECRET} second line minted value`,
    );
});

test('without a clock a secret that carries its expiry is held for good', () => {
    const learned = new Learned(8);
    const gone = new Date('1970-01-01T00:00:00Z');
    learned.keep(new Secret(SECRET).withExpires(gone));
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret('minted value').withExpires(gone)));
    expect(learned.redactor().text(`${SECRET} minted value`)).toBe('[REDACTED] [REDACTED]');
});

test('a value learned with its expiry keeps the latest one when it is sent again without one', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T02:00:00Z'));
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T01:00:00Z'));
    clock.set(new Date('1970-01-01T01:40:00Z'));
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET, 'minted')));
    clock.set(new Date('1970-01-01T02:10:00Z'));
    expect(learned.redactor().text(SECRET)).toBe('[REDACTED]');
    clock.set(new Date('1970-01-01T02:10:01Z'));
    expect(learned.redactor().text(SECRET)).toBe(SECRET);
});

test('a value kept for good after it was kept with an expiry is held for good', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    learned.keepUntil(new Secret(SECRET), new Date('1970-01-01T01:00:00Z'));
    learned.keep(new Secret(SECRET));
    clock.set(new Date('1971-01-01T00:00:00Z'));
    learned.sent(SecretText.of(new Secret(SECRET)));
    expect(learned.redactor().text(SECRET)).toBe('[REDACTED]');
});

test('a value sent before its expiry was known keeps the day it was given', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET)));
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T01:00:00Z'));
    clock.set(new Date('1970-01-01T02:00:00Z'));
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET)));
    clock.set(new Date('1970-01-02T00:00:00Z'));
    expect(learned.redactor().text(SECRET)).toBe('[REDACTED]');
    clock.set(new Date('1970-01-02T00:00:01Z'));
    expect(learned.redactor().text(SECRET)).toBe(SECRET);
});

test('a value sent with no expiry known takes none of another value', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T01:00:00Z'));
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret('swordfish1')));
    clock.set(new Date('1970-01-01T02:00:00Z'));
    expect(learned.redactor().text(`${SECRET} swordfish1`)).toBe(`${SECRET} [REDACTED]`);
});

test('the expiry a value is remembered by is the latest it was kept with', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock);
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T02:00:00Z'));
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T01:00:00Z'));
    // Held five hours past its expiry from now on, a value sent again is held past the latest.
    learned.margin(5 * 60 * 60);
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET, 'minted')));
    clock.set(new Date('1970-01-01T06:30:00Z'));
    expect(learned.redactor().text(SECRET)).toBe('[REDACTED]');
    clock.set(new Date('1970-01-01T07:00:01Z'));
    expect(learned.redactor().text(SECRET)).toBe(SECRET);
});

test('a learner says how many values are many, before and past them', () => {
    expect(new Learned(8).many()).toBe(Learned.MANY_VALUES);
    const learned = new Learned(8).crowdedPast(1);
    expect(learned.many()).toBe(1);
    learned.keep(new Secret('another value'));
    learned.keep(new Secret('a third value'));
    expect(learned.crowded()).toBe(2);
    expect(learned.many()).toBe(1);
});

test('a redactor is made once while no value is past its time, that time itself included', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0);
    learned.keepUntil(new Secret(SECRET), new Date('1970-01-01T00:00:10Z'));
    const made = learned.redactor();
    expect(learned.redactor()).toBe(made);
    clock.set(new Date('1970-01-01T00:00:10Z'));
    expect(learned.redactor()).toBe(made);
    clock.set(new Date('1970-01-01T00:00:11Z'));
    expect(learned.redactor()).not.toBe(made);
    expect(learned.redactor().text(SECRET)).toBe(SECRET);
});

test('a value that ends in a line break is held, and its line', () => {
    const learned = new Learned(1);
    learned.keep(new Secret('first\n'));
    expect(learned.redactor().text('first|first\n')).toBe('[REDACTED]|[REDACTED]');
});

test('a gate holds no value whose time is past', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0);
    learned.keepUntil(new Secret(SECRET), new Date('1970-01-01T00:00:00Z'));
    expect(learned.gate().finds(SECRET)).toBe(true);
    clock.set(new Date('1970-01-01T00:00:01Z'));
    expect(learned.gate().finds(SECRET)).toBe(false);
});

test('crowding is told once each time it becomes so, the values whose time is past let go first', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0).crowdedPast(1);
    const now = new Date('1970-01-01T00:00:00Z');
    learned.keepUntil(new Secret('a value let go'), now);
    learned.keep(new Secret('another value'));
    expect(learned.crowded()).toBe(2);
    learned.keepUntil(new Secret('a third value'), now);
    expect(learned.crowded(), 'told once while it stays so').toBeUndefined();
    clock.set(new Date('1970-01-01T00:00:01Z'));
    // The two let go leave one, which is not many, and the next makes two, which is.
    learned.keepUntil(new Secret('a fourth value'), new Date('1970-01-02T00:00:00Z'));
    expect(learned.crowded()).toBe(2);
});
