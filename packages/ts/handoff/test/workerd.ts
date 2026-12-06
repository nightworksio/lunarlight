// The cases `tools/workerd.ts` runs inside workerd, since `vectors/` holds none for the hand-off:
// a module that matches, each way one does not, and each way an error is read.
import type { Vector } from '../../tools/vectors.ts';

const input = { engine: 'redact', version: '1.2.3', asks: ['Redactor'] };
const matches = { exports: ['Redactor'], versions: { redact: '1.2.3', webhook: '9.9.9' } };

/** Each case, and what it answers. */
export function cases(): Vector[] {
    return [
        {
            path: 'handoff/test/workerd.ts#modules',
            input: {
                ...input,
                modules: [
                    matches,
                    null,
                    matches,
                    'redact',
                    { exports: [], versions: { redact: '1.2.3' } },
                    { exports: ['Redactor'], versions: { redact: '1.2.4' } },
                    { exports: ['Redactor'], versions: { webhook: '1.2.3' } },
                    { exports: ['Redactor'], versions: null },
                ],
                thrown: { kind: 'request', message: 'no JSON' },
            },
            expect: {
                ok: {
                    said: [
                        [false, 'no module was given'],
                        [true, null],
                        [false, 'what was given is no module'],
                        [true, null],
                        [false, 'what was given is no module'],
                        [
                            false,
                            'the module exports no Redactor: it is not started, or was built without redact',
                        ],
                        [false, 'the module carries redact 1.2.4, and this package is 1.2.3'],
                        [false, 'the module names no version of redact'],
                        [false, 'the module names no version of redact'],
                    ],
                    thrown: ['TypeError', 'no JSON'],
                },
            },
        },
        {
            path: 'handoff/test/workerd.ts#own',
            input: { ...input, thrown: { kind: 'known', message: 'too short' } },
            expect: {
                ok: { said: [[false, 'no module was given']], thrown: ['RangeError', 'too short'] },
            },
        },
        {
            path: 'handoff/test/workerd.ts#other',
            input: { ...input, thrown: { kind: 'unheard_of', message: 'more' } },
            expect: { ok: { said: [[false, 'no module was given']], thrown: 'unheard_of' } },
        },
    ];
}
