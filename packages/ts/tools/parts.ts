// How the TypeScript packages split a component's vectors between them, where more than one
// answers part of it: `partOf` holds each split to cover every vector the packages answer exactly
// once.

/**
 * `crypto`'s: the values, keys, tokens and certificates the package reads with its own code, and
 * what `crypto-rustcrypto` answers for it, the signatures, the agreements, the sealed values, the
 * push messages and the bundles, whose implementations are Rust's.
 */
export const CRYPTO_PARTS: Readonly<Record<string, readonly string[]>> = {
    crypto: [
        'algorithm/',
        'der/',
        'der-tag/',
        'der-write/',
        'pem/',
        'cose-key/',
        'key/',
        'ecdsa/',
        'jwk-set/',
        'jws/',
        'claims/',
        'jwt/',
        'x509/read/',
        'x509/list/',
        'x509/points/',
        'x509/names/',
        'vapid/key/',
        'vapid/subject/',
        'parts/',
        'digest/',
        'hash/',
        'bucket/',
        'rollout/',
        'jwk-write/',
        'password/',
        'coded-read/',
    ],
    'crypto-rustcrypto': [
        'sign/',
        'verify/',
        'agree/',
        'agreement-public/',
        'seal/',
        'open/',
        'seal-under/',
        'open-under/',
        'push-seal/',
        'push-open/',
        'coded-seal/',
        'coded-open/',
        'vapid/token/',
        'x509/chain/',
        'x509/make/',
        'x509/issue/',
        'x509/authority/',
        'pkcs12/',
        'pkcs12-read/',
        'drawn/',
        'x5c/',
        'hmac/',
        'hmac-holds/',
    ],
};

/**
 * `http`'s: what the package reads, writes and judges with its own code, and the path templates
 * `cassette` reads to check a recording's (`template/check/`). Filling and matching a template are
 * marked as no TypeScript package's.
 */
export const HTTP_PARTS: Readonly<Record<string, readonly string[]>> = {
    http: [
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
    ],
    cassette: ['template/check/'],
};
