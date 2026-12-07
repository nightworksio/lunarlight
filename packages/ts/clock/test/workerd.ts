// The cases `tools/workerd.ts` runs inside workerd, since `vectors/` holds none for the clock: a
// stopped clock moved forwards and back and set, and the host's clock.
import type { Vector } from '../../tools/vectors.ts';

/** Each case, and what it answers. */
export function cases(): Vector[] {
    return [
        {
            path: 'clock/test/workerd.ts#stopped',
            input: {
                at: '2027-01-15T08:00:00.999Z',
                steps: [2, -1002, '1969-12-31T23:59:59.250Z'],
            },
            expect: {
                ok: {
                    told: [
                        '2027-01-15T08:00:00.999Z',
                        '2027-01-15T08:00:01.001Z',
                        '2027-01-15T07:59:59.999Z',
                        '1969-12-31T23:59:59.250Z',
                    ],
                    host: true,
                },
            },
        },
    ];
}
