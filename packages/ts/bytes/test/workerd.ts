// The cases `tools/workerd.ts` runs inside workerd, since `vectors/` holds none for these helpers:
// a text and bytes that every reading agrees on, and ones only the lenient readings take.
import type { Vector } from '../../tools/vectors.ts';

/** Each case, and what it answers. */
export function cases(): Vector[] {
    return [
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
    ];
}
