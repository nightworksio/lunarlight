// What was caught, read as the class it is or thrown again.
import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import { RefusedAt, thrownAs } from '../src/index.ts';

class Own extends RefusedAt<'wrong'> {
    private constructor(at: number) {
        super('wrong', 'it is wrong', at);
    }

    static at(at: number): Own {
        return new Own(at);
    }
}

test('what was caught is answered as the class it is, one whose constructor is private too', () => {
    const own = Own.at(3);
    expect(thrownAs(own, Own)).toBe(own);
    expect(thrownAs(own, RefusedAt).at).toBe(3);
});

test('what is of another class is thrown again as it is, whatever it is', () => {
    for (const other of [
        new TypeError('a host'),
        new RefusedAt('wrong', 'it is', 1),
        'a text',
        0,
    ]) {
        expect(thrown(() => thrownAs(other, Own))).toBe(other);
    }
    expect(thrown(() => thrownAs(undefined, Own))).toBeUndefined();
});
