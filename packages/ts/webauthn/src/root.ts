// A root as every configuration here writes one.

import { x509 } from '@nightworksio/lunarlight-crypto';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import { readOr, refuse } from './error.ts';

/**
 * The root `written` writes, a certificate in DER in base64 with its padding, as every
 * configuration writes one, or a refusal of `roots`.
 */
export function root(written: string): x509.Certificate {
    return readOr('roots', () => x509.Certificate.read(fromBase64(written) ?? refuse('roots')));
}
