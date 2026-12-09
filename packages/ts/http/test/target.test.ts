import { expect, test } from 'vitest';

import { Target, TargetError } from '../src/index.ts';

test('a target is kept as it arrived, and bound as the caller says', () => {
    expect(Target.read('/a?b=c').asStr()).toBe('/a?b=c');
    expect(() => Target.read('/abc', 3)).toThrow(new TargetError('too_long', 3));
    expect(() => Target.read('/é?a#b')).toThrow(new TargetError('not_origin', 5));
    expect(new TargetError('trimmed', 1).message).toBe(
        "a segment of the target's path ends in a dot or a space, encoded slashes included, at byte 1",
    );
});

test('what an encoded slash parts a segment into is held to the rules of a segment', () => {
    expect(Target.read('/Artists/AC%2FDC').segments()).toEqual(['Artists', 'AC/DC']);
    expect(() => Target.read('/public%2F..%2Fadmin')).toThrow(new TargetError('segment', 1));
    expect(() => Target.read('/a/b%2F')).toThrow(new TargetError('segment', 3));
    expect(() => Target.read('/b/a.%2Fc')).toThrow(new TargetError('trimmed', 3));
    expect(() => Target.read('/a%0D%0Ab')).toThrow(new TargetError('control', 2));
    expect(() => Target.read('/a%7F')).toThrow(new TargetError('control', 2));
    expect(Target.read('/a?b=%00').query()).toBe('b=%00');
});
