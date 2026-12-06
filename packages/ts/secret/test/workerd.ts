// The cases `tools/workerd.ts` runs inside workerd, since `vectors/` holds none for secret: a secret
// with a name and one without, alone and inside a text.
import type { Vector } from '../../tools/vectors.ts';

/** Each case, and what it shows. */
export function cases(): Vector[] {
    const value = 'specimen-value-1234';
    const text = (secret: string) => `redis://cache:${secret}@cache`;
    const unnamed = (secret: string) => secret === '[REDACTED]';
    const cloned = (secret: string) => (unnamed(secret) ? {} : { name: 'TOKEN' });
    const answered = (secret: string) => {
        const held = text(secret);
        const segments: unknown[] = ['redis://cache:', secret, '@cache'];
        return {
            shown: [
                secret,
                `(${secret})`,
                held,
                `(${held})`,
                JSON.stringify(secret),
                JSON.stringify([['name', unnamed(secret) ? null : 'TOKEN']]),
                JSON.stringify(cloned(secret)),
                JSON.stringify(held),
                JSON.stringify([['segments', segments]]),
                JSON.stringify({ segments: segments.with(1, cloned(secret)) }),
                JSON.stringify({ secret, held }),
                JSON.stringify([
                    ['secret', secret],
                    ['held', held],
                ]),
                JSON.stringify({
                    secret: cloned(secret),
                    held: { segments: segments.with(1, cloned(secret)) },
                }),
            ],
            leaks: false,
            exposed: [value, text(value)],
        };
    };
    return [
        {
            path: 'secret/test/workerd.ts#unnamed',
            input: { value, around: ['redis://cache:', '@cache'] },
            expect: { ok: answered('[REDACTED]') },
        },
        {
            path: 'secret/test/workerd.ts#named',
            input: { value, name: 'TOKEN', around: ['redis://cache:', '@cache'] },
            expect: { ok: answered('[REDACTED:TOKEN]') },
        },
    ];
}
