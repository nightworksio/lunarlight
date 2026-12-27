// The logins of a long text are found without looking at a character of it again and again.
import { expect, test } from 'vitest';

import { Logins } from '../src/logins.ts';

/** The most that is looked at for each character: once by each that looks, and where one ends. */
const MOST = 18;

test('a text of many addresses is looked at once', () => {
    for (const piece of ['://', 'a:b', '@', '1:1', 'a:b/@', '%3A%2F%2Fa:1', ' ', '[', '?']) {
        const text = piece.repeat(Math.floor(65_536 / piece.length));
        const logins = new Logins(text);
        for (let start = 0; start < text.length; start += 1) {
            logins.ends(start);
        }
        expect(logins.looked(), piece).toBeLessThanOrEqual(MOST * text.length);
    }
});
