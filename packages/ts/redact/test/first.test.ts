// The module the documentation opens with (first.ts) cleans a line as its comment says.
import { expect, test } from 'vitest';

import { cleaned } from './first.ts';

test('the first module of the documentation cleans a line', () => {
    expect(cleaned('login failed for hunter2')).toBe(
        'login failed for [REDACTED:DATABASE_PASSWORD]',
    );
    expect(cleaned('GET /export?page=2')).toBe('GET /export?page=2');
});
