// The cases `tools/workerd.ts` runs inside workerd, since `vectors/idna/` holds the grammar of a
// host's name alone, which `bytes` answers: names UTS #46 keeps and does not, by each of its
// checks, and labels IDNA2008 takes and does not, so that the tables are read there as here.
import type { Vector } from '../../tools/vectors.ts';

/** Each case, and what it answers. */
export function cases(): Vector[] {
    return [
        {
            path: 'idna/test/workerd.ts#names',
            input: {
                names: [
                    'api.example',
                    'xn--bcher-kva.example',
                    'xn--4dbc.example',
                    'xn--11b6iy14e.example',
                    'xn--ngba799q.example',
                    'xn--a.example',
                    'xn--abc-.example',
                    '1a.xn--kgbechtv',
                    'xn--a-0hc.example',
                    'xn--1ug.example',
                    'xn--a-ubb.example',
                    'xn--ab-uub.example',
                    'xn--ypd8q.example',
                    'xn--bcher-2pa.example',
                ],
                labels: ['b\u00fccher', 'B\u00fccher', '\u0915\u094d\u200d', 'a\u200c'],
                written: ['xn--bcher-kva', 'xn--abc-', 'xn--bcher-2pa', 'ab-bcher-kva'],
            },
            expect: {
                ok: {
                    kept: [
                        true,
                        true,
                        true,
                        true,
                        true,
                        false,
                        false,
                        false,
                        false,
                        false,
                        false,
                        false,
                        false,
                        false,
                    ],
                    labels: [true, false, true, false],
                    written: ['b\u00fccher', null, null, null],
                },
            },
        },
    ];
}
