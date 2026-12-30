import { expect, test } from 'vitest';

import { Duration } from '../src/index.ts';

test('a length is read as RFC 5545 writes one, and written in its one spelling', () => {
    for (const [text, written] of [
        ['P1W', 'P1W'],
        ['P7D', 'P1W'],
        ['P15DT5H0M20S', 'P15DT5H20S'],
        ['PT90M', 'PT1H30M'],
        ['PT36H', 'PT36H'],
        ['-PT15M', '-PT15M'],
        ['+P1D', 'P1D'],
        ['p1dt1h', 'P1DT1H'],
        ['PT0S', 'PT0S'],
        ['P0D', 'PT0S'],
        ['-P0W', 'PT0S'],
        ['PT1H5S', 'PT1H5S'],
        ['PT5S', 'PT5S'],
    ]) {
        expect(Duration.parse(String(text))?.toString(), text).toBe(written);
    }
    for (const text of [
        '',
        'P',
        'PT',
        'P1DT',
        '1D',
        'P1W2D',
        'PT1D',
        'PT1M1H',
        'PT1H1H',
        'P-1D',
        'P1.5D',
        'P4294967296D',
        'PT4294967296S',
        'P613566757W',
        'PT1193047H',
        '--P1D',
        'P1DX',
        'PTH',
        'PT1W',
        'P1Y',
        'P1D1D',
        'P1DT1.5H',
        'PT1H2X',
        'PT4294967295S1S',
    ]) {
        expect(Duration.parse(text), text).toBeUndefined();
    }
});
