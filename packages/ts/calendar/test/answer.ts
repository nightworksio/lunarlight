// What this package answers for a vector of `vectors/calendar/`, whose shapes are written at the
// head of `crates/lunarlight-calendar/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { civil, days, daysIn, leap, weekday } from '../src/index.ts';

/** What this package answers for `input`, by its kind: an answer for each item of its list. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'days': {
            const { dates } = fields(rest, ['dates']);
            return list(dates).map((date) => {
                const [year, month, day] = numbers(date, 3);
                return days(year, month, day) ?? null;
            });
        }
        case 'civil': {
            const { days: counts } = fields(rest, ['days']);
            return list(counts).map((count) => civil(number(count)));
        }
        case 'days_in': {
            const { months } = fields(rest, ['months']);
            return list(months).map((given) => {
                const [year, month] = numbers(given, 2);
                return daysIn(year, month);
            });
        }
        case 'leap': {
            const { years } = fields(rest, ['years']);
            return list(years).map((year) => leap(number(year)));
        }
        case 'weekday': {
            const { days: counts } = fields(rest, ['days']);
            return list(counts).map((count) => weekday(number(count)));
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The `length` numbers `value` lists, and no other. */
function numbers(value: unknown, length: 3): [number, number, number];
function numbers(value: unknown, length: 2): [number, number];
function numbers(value: unknown, length: number): number[] {
    const all = list(value).map(number);
    if (all.length !== length) {
        throw new TypeError(`${JSON.stringify(value)} is not ${String(length)} numbers`);
    }
    return all;
}
