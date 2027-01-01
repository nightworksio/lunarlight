// A value written on one line in brackets, whose keys are held to what brackets take.
import { expect, test } from 'vitest';

import { flowOf } from '../src/layout.ts';
import type { Piece } from '../src/tree.ts';

test('a key within brackets is quoted where it holds one or a comma', () => {
    const pieces: Piece[] = [
        { kind: 'open', mapping: true, empty: false },
        { kind: 'key', name: 'a, b' },
        { kind: 'scalar', value: 'x' },
        { kind: 'key', name: 'c]' },
        { kind: 'scalar', value: 'y' },
        { kind: 'close', mapping: true },
    ];
    expect(flowOf(pieces, 'core')).toBe("{'a, b': x, 'c]': y}");
});
