// `trimmedEnd`, which every package takes a run of one character off the end of a text with.
import { expect, test } from 'vitest';

import { trimmedAscii, trimmedEnd } from '../src/index.ts';

test('trimmedEnd takes off a character from the end alone, in time that grows with the text', () => {
    expect(trimmedEnd('a..', '.')).toBe('a');
    expect(trimmedEnd('...', '.')).toBe('');
    expect(trimmedEnd('a.b', '.')).toBe('a.b');
    expect(trimmedEnd('', '.')).toBe('');
    const long = `${'.'.repeat(200_000)}x`;
    const started = performance.now();
    expect(trimmedEnd(long, '.')).toBe(long);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test('trimmedAscii takes off ASCII white space at both ends and keeps a vertical tab and spaces past ASCII', () => {
    expect(trimmedAscii(' \t\n\f\ra b\r\n')).toBe('a b');
    expect(trimmedAscii('\va\v')).toBe('\va\v');
    expect(trimmedAscii('\u00a0a\u3000')).toBe('\u00a0a\u3000');
    expect(trimmedAscii('   ')).toBe('');
    expect(trimmedAscii('')).toBe('');
});
