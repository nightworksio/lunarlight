import { inspect } from 'node:util';

import {
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP_MILLIS,
} from '@nightworksio/lunarlight-shared';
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
});

test('a value is removed in every spelling where it is asked to be', () => {
    const learned = new Learned(8).spelled();
    learned.keep(new Secret(SECRET));
    expect(learned.redactor().text(btoa(SECRET))).toBe('[REDACTED]');
});

test('how values are held is set before the first and refused after', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const secret = new Secret(SECRET);
    const settles: ((learned: Learned) => unknown)[] = [
        (learned) => {
            learned.keep(secret);
        },
        (learned) => {
            learned.keepUntil(secret, new Date('1970-01-01T00:00:00Z'));
        },
        (learned) => {
            learned.sent(SecretText.of('Bearer ').andSecret(secret));
        },
        (learned) => learned.crowded(),
        (learned) => learned.redactor(),
        (learned) => learned.gate(),
    ];
    const sets: ((learned: Learned) => unknown)[] = [
        (learned) => learned.timed(clock),
        (learned) => learned.margin(1),
        (learned) => learned.retained(1),
        (learned) => learned.crowdedPast(1),
        (learned) => learned.spelled(),
    ];
    for (const settle of settles) {
        const learned = new Learned(8).crowdedPast(7);
        // How many are many is no question to what is held, and settles nothing.
        expect(learned.many()).toBe(7);
        for (const set of sets) {
            expect(set(learned)).toBe(learned);
        }
        learned.crowdedPast(8);
        settle(learned);
        for (const set of sets) {
            expect(() => set(learned)).toThrow(
                new TypeError('how the values are held is set before the first is learned'),
            );
        }
        expect(learned.many()).toBe(8);
    }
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

test('a value is let go at the last time there is, and by no clock past it or before the first', () => {
    for (const [now, said] of [
        [LATEST_TIMESTAMP_MILLIS, SECRET],
        [LATEST_TIMESTAMP_MILLIS + 1, '[REDACTED]'],
        [8_640_000_000_000_000, '[REDACTED]'],
        [EARLIEST_TIMESTAMP_MILLIS - 1, '[REDACTED]'],
        [Number.NaN, '[REDACTED]'],
    ] as const) {
        const learned = new Learned(8).margin(0).timed({ now: () => new Date(now) });
        learned.keepUntil(new Secret(SECRET), new Date(LATEST_TIMESTAMP_MILLIS - 1));
        expect(learned.redactor().text(SECRET), String(now)).toBe(said);
        // What was made stays where nothing was let go.
        expect(learned.redactor()).toBe(learned.redactor());
    }
});

test('a value sent while the clock tells no time is held for as long as the process runs', () => {
    for (const [now, said] of [
        [EARLIEST_TIMESTAMP_MILLIS, '[REDACTED]'],
        [EARLIEST_TIMESTAMP_MILLIS + 1, SECRET],
        [LATEST_TIMESTAMP_MILLIS + 1, '[REDACTED]'],
    ] as const) {
        const clock = new StoppedClock(new Date(now));
        const learned = new Learned(8).timed(clock);
        learned.sent(SecretText.of('Bearer ').andSecret(new Secret(SECRET)));
        clock.set(new Date(0));
        expect(learned.redactor().text(SECRET), String(now)).toBe(said);
    }
});

test('a length of time below none, or that is none, is refused', () => {
    const learned = new Learned(8);
    for (const seconds of [-1, -0.001, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 64]) {
        for (const set of [() => learned.margin(seconds), () => learned.retained(seconds)]) {
            expect(set, String(seconds)).toThrow(
                new RangeError(
                    'the seconds are no duration: not a number, below none, or past what one holds',
                ),
            );
        }
    }
    expect(learned.margin(0).retained(2 ** 63)).toBe(learned);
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

test('each line of a value is held, whatever ends its lines', () => {
    for (const value of [
        'first\rsecond\rthird',
        'first\r\nsecond\r\nthird',
        'first\r\nsecond\rthird\n',
        'first\n\rsecond\r\rthird\n\n',
    ]) {
        const learned = new Learned(1);
        learned.keep(new Secret(value));
        const redactor = learned.redactor();
        expect(redactor.text('first|second|third|x'), value).toBe(
            '[REDACTED]|[REDACTED]|[REDACTED]|x',
        );
        expect(redactor.text(`whole: ${value}`), value).toBe('whole: [REDACTED]');
    }
});

test('no other character ends a line of a value', () => {
    const learned = new Learned(1);
    learned.keep(new Secret('first\u2028second\u0085third'));
    expect(learned.redactor().text('first|second|third')).toBe('first|second|third');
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
    const learned = new Learned(8).forGood();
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
    // Held five hours past its expiry, a value sent again is held past the latest.
    const learned = new Learned(8).timed(clock).margin(5 * 60 * 60);
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T02:00:00Z'));
    learned.keepUntil(new Secret(SECRET, 'app'), new Date('1970-01-01T01:00:00Z'));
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

test('a value is not spelled unless it is asked to be', () => {
    const learned = new Learned(8);
    learned.keep(new Secret(SECRET));
    expect(learned.redactor().text(btoa(SECRET))).toBe(btoa(SECRET));
    // A value escaped in a URL is no spelling, and is removed all the same.
    expect(learned.redactor().text('hunter2%68unter2')).toBe('[REDACTED]');
});

test('a value kept without a clock is held for good, by the name it was first kept by', () => {
    const learned = new Learned(8).forGood();
    const gone = new Date('1970-01-01T00:00:00Z');
    learned.keepUntil(new Secret(SECRET), gone);
    learned.keep(new Secret('another value').withExpires(gone));
    expect(learned.redactor().text(`${SECRET} another value`)).toBe('[REDACTED] [REDACTED]');
    // Neither holds it longer than the other, whenever each expires.
    const named = new Learned(8).forGood();
    named.keepUntil(new Secret(SECRET, 'FIRST'), gone);
    named.keepUntil(new Secret(SECRET, 'SECOND'), new Date('1971-01-01T00:00:00Z'));
    const report = new Map<string, number>();
    expect(named.redactor().text(SECRET, report)).toBe('[REDACTED]');
    expect(Object.fromEntries(report)).toEqual({ 'known:FIRST': 1 });
});

test('a blank value or line is not held, and counts toward no crowd', () => {
    const learned = new Learned(1).crowdedPast(1);
    learned.keep(new Secret(' \t'));
    learned.keep(new Secret('first\n'));
    learned.sent(SecretText.of('Bearer ').andSecret(new Secret('\u00a0')));
    expect(learned.crowded()).toBe(2);
});

test('each value is let go at its own time, the soonest first', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0);
    learned.keepUntil(new Secret('a first value'), new Date('1970-01-01T00:00:01Z'));
    learned.keepUntil(new Secret('a second value'), new Date('1970-01-01T00:00:02Z'));
    learned.keepUntil(new Secret('a third value'), new Date('1970-01-01T00:00:03Z'));
    const all = 'a first value, a second value, a third value';
    clock.set(new Date('1970-01-01T00:00:02Z'));
    expect(learned.redactor().text(all)).toBe('a first value, [REDACTED], [REDACTED]');
    clock.set(new Date('1970-01-01T00:00:03Z'));
    expect(learned.redactor().text(all)).toBe('a first value, a second value, [REDACTED]');
});

test('each way of learning a value lets go of those past their time first', () => {
    const learnings: ((learned: Learned, secret: Secret) => void)[] = [
        (learned, secret) => {
            learned.keep(secret);
        },
        (learned, secret) => {
            learned.sent(SecretText.of('Bearer ').andSecret(secret));
        },
    ];
    for (const learn of learnings) {
        const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
        const learned = new Learned(8).timed(clock).margin(0).crowdedPast(1);
        learned.keepUntil(new Secret('a value let go'), new Date('1970-01-01T00:00:00Z'));
        learned.keep(new Secret('another value'));
        expect(learned.crowded()).toBe(2);
        clock.set(new Date('1970-01-01T00:00:01Z'));
        // The one let go leaves one, which is not many, and the next makes two, which is.
        learn(learned, new Secret('a third value'));
        expect(learned.crowded()).toBe(2);
    }
});

test('a crowd gone before it is asked about is not told, and the next one is', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0).crowdedPast(1);
    learned.keepUntil(new Secret('a value let go'), new Date('1970-01-01T00:00:00Z'));
    learned.keep(new Secret('another value'));
    clock.set(new Date('1970-01-01T00:00:01Z'));
    expect(learned.crowded(), 'one is left, which is not many').toBeUndefined();
    learned.keep(new Secret('a third value'));
    expect(learned.crowded()).toBe(2);
});

test('a crowd that stays a crowd while values are let go is told once', () => {
    const clock = new StoppedClock(new Date('1970-01-01T00:00:00Z'));
    const learned = new Learned(8).timed(clock).margin(0).crowdedPast(1);
    learned.keep(new Secret('a first value'));
    learned.keep(new Secret('a second value'));
    learned.keepUntil(new Secret('a value let go'), new Date('1970-01-01T00:00:00Z'));
    expect(learned.crowded()).toBe(3);
    clock.set(new Date('1970-01-01T00:00:01Z'));
    learned.keep(new Secret('a third value'));
    expect(learned.crowded()).toBeUndefined();
});

test('however many values are held, those past their time are let go', () => {
    // More than a call takes arguments: some hundred thousand.
    const many = 400_000;
    const clock = new StoppedClock(new Date(0));
    const learned = new Learned(8).timed(clock).margin(0);
    for (let at = 0; at < many; at++) {
        learned.keepUntil(new Secret(`a value ${String(at)}`), new Date(at % 2 === 0 ? 1 : 2));
    }
    clock.set(new Date(2));
    expect(learned.crowded()).toBe(many / 2);
    clock.set(new Date(3));
    expect(learned.crowded()).toBeUndefined();
    expect(learned.gate().finds('a value 1')).toBe(false);
});

test("values are let go by the host's clock unless they are held for good", () => {
    const gone = new Date('1970-01-01T00:00:00Z');
    const timed = new Learned(8);
    timed.keepUntil(new Secret(SECRET), gone);
    expect(timed.redactor().text(SECRET)).toBe(SECRET);
    const held = new Learned(8).forGood();
    held.keepUntil(new Secret(SECRET), gone);
    expect(held.redactor().text(SECRET)).toBe('[REDACTED]');
});
