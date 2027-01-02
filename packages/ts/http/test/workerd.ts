// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/http/` this package
// answers, as `HTTP_PARTS` in `tools/parts.ts` splits them with `cassette`, which checks a path
// template; filling and matching one are marked as no TypeScript package's. A case of any of them
// but `date/`, `retry-after/`, `structured/dictionary/` and `resolve/` carries its path in its
// input, which says what it asks.
import { partOf } from '../../tools/files.ts';
import { HTTP_PARTS } from '../../tools/parts.ts';
import type { Vector } from '../../tools/vectors.ts';

/** The cases whose input alone does not say what they ask. */
const NAMED = [
    'date-write/',
    'mail-date/',
    'host/',
    'base/',
    'rate-limit/',
    'refusal/',
    'announced/',
    'link/',
    'next/',
    'percent/',
    'media/',
    'cookie/',
    'coding/',
    'idempotency/',
    'unanswered/',
    'call/',
    'authorization/',
    'credential/',
    'target/',
    'multipart/',
    'poll/read/',
    'proxy/',
    'range/',
    'received/',
    'local/',
    'session/',
    'token/',
    'segment/',
    'bound/',
    'form/',
    'quota/',
    'retirement/',
    'security/',
    'cache-control/',
    'entity-tag/',
    'conditions/',
];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return partOf('http', HTTP_PARTS, 'http').map((vector) =>
        NAMED.some((part) => vector.path.startsWith(part))
            ? { ...vector, input: { ...vector.input, case: vector.path } }
            : vector,
    );
}
