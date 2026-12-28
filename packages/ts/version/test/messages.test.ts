// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import { PatternError } from '../src/pattern.ts';
import * as messages from '../src/messages.ts';

test.each([
    [
        messages.patternTooLong(3),
        'a bump pattern is longer than 3 bytes',
        'version.pattern.too_long',
        { limit: 3 },
    ],
    [
        messages.patternUnclosed(),
        'a bump pattern closes each {placeholder}',
        'version.pattern.unclosed',
        {},
    ],
    [
        messages.patternUnknown('x-placeholder'),
        'a bump pattern names {package}, {from} and {to}, not {x-placeholder}',
        'version.pattern.unknown',
        { placeholder: null },
    ],
    [
        messages.patternRepeated('x-placeholder'),
        'a bump pattern names {x-placeholder} once',
        'version.pattern.repeated',
        { placeholder: 'x-placeholder' },
    ],
    [
        messages.patternNoPackage(),
        'a bump pattern names the package as {package}',
        'version.pattern.no_package',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new PatternError('no_package').said)).toBe(
        '{"id":"version.pattern.no_package","arguments":{}}',
    );
});
