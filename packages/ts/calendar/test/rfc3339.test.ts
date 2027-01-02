// A date, a time and a moment are those RFC 3339 writes, as the Rust crate tells them.
import { expect, test } from 'vitest';

import { isDate, isDateTime, isTime } from '../src/index.ts';

test('a date and a time are those RFC 3339 writes', () => {
    expect(isDateTime('2026-12-15T09:30:00.5+01:00')).toBe(true);
    expect(isDateTime('2026-12-15t09:30:00z')).toBe(true);
    expect(isDateTime('1998-12-31T23:59:60Z')).toBe(true);
    expect(isDateTime('1998-12-31T23:59:60+00:01')).toBe(false);
    expect(isDateTime('2026-12-15T09:30:00')).toBe(false);
    expect(isDateTime('2026-12-15X09:30:00Z')).toBe(false);
    expect(isDateTime('2026-12-15 09:30:00Z')).toBe(false);
    expect(isDateTime('2026-12-15')).toBe(false);
    expect(isDateTime('2026-12-15T09:30:00Zx')).toBe(false);
    expect(isDate('2000-02-29')).toBe(true);
    expect(isDate('2100-02-29')).toBe(false);
    expect(isDate('2026-01-31')).toBe(true);
    expect(isDate('2026-12-01')).toBe(true);
    expect(isDate('2026-04-31')).toBe(false);
    expect(isDate('2026-12-00')).toBe(false);
    expect(isDate('2026-13-01')).toBe(false);
    expect(isDate('2026-12-15x')).toBe(false);
    expect(isDate('2026/12/15')).toBe(false);
    expect(isDate('ab26-12-15')).toBe(false);
    expect(isDate('\u0968\u0966\u0968\u096c-12-15')).toBe(false);
    expect(isTime('00:29:60-23:30')).toBe(true);
    expect(isTime('00:29:60-23:29')).toBe(false);
    expect(isTime('23:59:60Z')).toBe(true);
    expect(isTime('23:58:60Z')).toBe(false);
    expect(isTime('12:00:00.Z')).toBe(false);
    expect(isTime('12:00:00+0100')).toBe(false);
    expect(isTime('12:00:00+23:59')).toBe(true);
    expect(isTime('12:00:00+24:00')).toBe(false);
    expect(isTime('12:00:00+00:60')).toBe(false);
    expect(isTime('12:00:00*00:00')).toBe(false);
    expect(isTime('24:00:00Z')).toBe(false);
    expect(isTime('12:60:00Z')).toBe(false);
    expect(isTime('12:00:61Z')).toBe(false);
    expect(isTime('12:00')).toBe(false);
    expect(isTime('12-00-00Z')).toBe(false);
    expect(isTime('12:00:00.123456789Z')).toBe(true);
});
