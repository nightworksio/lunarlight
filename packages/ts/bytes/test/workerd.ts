// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/bytes/`, which are the
// reader's and `isLowerHex`'s, and beside them, since `vectors/` holds none for the other helpers,
// a text and bytes that every reading agrees on, ones only the lenient readings take, and JSON
// whose integers are told by the engine's own source of each number.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Each case, and what it answers. */
export function cases(): Vector[] {
    return [
        ...vectorsOf('bytes'),
        {
            path: 'bytes/test/workerd.ts#plain',
            input: { text: 'Aé', bytes: [0xef, 0xbb, 0xbf, 0x66], base64: 'Zg==' },
            expect: {
                ok: {
                    utf8: [0x41, 0xc3, 0xa9],
                    lower: 'aé',
                    strict: '\u{feff}f',
                    lossy: '\u{feff}f',
                    joined: [0xef, 0xbb, 0xbf, 0x66, 0xef, 0xbb, 0xbf, 0x66],
                    same: [true, false],
                    base64: ['77u/Zg==', '77u/Zg'],
                    read: [[0x66], [0x66]],
                },
            },
        },
        {
            path: 'bytes/test/workerd.ts#lenient',
            input: { text: '\u{212a}\u{d800}', bytes: [0x61, 0xff], base64: 'Zh' },
            expect: {
                ok: {
                    utf8: [0xe2, 0x84, 0xaa, 0xef, 0xbf, 0xbd],
                    lower: '\u{212a}\u{d800}',
                    strict: null,
                    lossy: 'a\u{fffd}',
                    joined: [0x61, 0xff, 0x61, 0xff],
                    same: [true, false],
                    base64: ['Yf8=', 'Yf8'],
                    read: [null, [0x66]],
                },
            },
        },
        {
            path: 'bytes/test/workerd.ts#exact',
            input: { json: '[7,-7,9007199254740993,1.0,1e3,0.5,"7"]' },
            expect: { ok: ['7n', '-7n', '9007199254740993n', 1, 1000, 0.5, '7'] },
        },
    ];
}
