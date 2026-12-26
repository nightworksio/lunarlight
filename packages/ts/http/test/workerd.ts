// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/http/date/`,
// `date-write/`, `mail-date/`, `retry-after/`, `structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/`, `refusal/`, `announced/`, `link/`,
// `next/`, `percent/`, `media/`, `cookie/`, `idempotency/`, `unanswered/`, `call/`, `authorization/`, `credential/`,
// `target/`, `multipart/`, `poll/read/`, `proxy/`, `range/`, `local/`, `session/`, `token/`, `segment/`, `coding/`,
// `bound/`, `form/`, `quota/`, `retirement/`, `security/`, `cache-control/`, `entity-tag/` and `conditions/`. The rest of the crate is Rust's
// alone. A case of any of them but `date/`, `retry-after/`, `structured/dictionary/` and `resolve/`
// carries its path in its input, which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = [
    'date/',
    'date-write/',
    'mail-date/',
    'retry-after/',
    'structured/dictionary/',
    'host/',
    'resolve/',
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
    return vectorsOf('http')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) =>
            NAMED.some((part) => vector.path.startsWith(part))
                ? { ...vector, input: { ...vector.input, case: vector.path } }
                : vector,
        );
}
