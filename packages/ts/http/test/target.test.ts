import { expect, test } from 'vitest';

import { Target, TargetError } from '../src/index.ts';

test('a target is kept as it arrived, and bound as the caller says', () => {
    expect(Target.read('/a?b=c').asStr()).toBe('/a?b=c');
    expect(() => Target.read('/abc', 3)).toThrow(new TargetError('too_long', 3));
    expect(() => Target.read('/é?a#b')).toThrow(new TargetError('not_origin', 5));
    expect(new TargetError('trimmed', 1).message).toBe(
        "a segment of the target's path ends in a dot or a space, at byte 1",
    );
});
