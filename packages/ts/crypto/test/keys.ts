// The keys and the small makers the crypto tests share: RFC 8037's and RFC 8410's keys, bytes
// written out, a DER sequence, and the kind of a refusal.
import { type Bytes } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import { SEQUENCE, write } from '../src/der.ts';
import { KeyError } from '../src/index.ts';
/** RFC 8037's key, appendix A. */
export const SEED = 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A';
export const X = '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo';
/** RFC 8410's key, section 10.3, as PKCS#8. */
export const PKCS8 = 'MC4CAQAwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhC';

export const okp = (more: object = {}): string =>
    JSON.stringify({ kty: 'OKP', crv: 'Ed25519', x: X, ...more });
export const bytes = (...values: number[]): Bytes => Uint8Array.from(values);
export const repeated = (value: number, length: number): Bytes =>
    new Uint8Array(length).fill(value);
export const decoded = (text: string): Bytes => fromBase64(text) ?? new Uint8Array();
export const sequence = (...parts: Bytes[]): Bytes => write(SEQUENCE, ...parts);

/** What `half` is, which the fixture holds. */
export function there<T>(half: T | undefined): T {
    if (half === undefined) {
        throw new TypeError('the fixture is a private key');
    }
    return half;
}

/** What `read` throws, by its kind, or nothing where it reads. */
export function refused(read: () => unknown): string | undefined {
    try {
        read();
    } catch (error) {
        if (error instanceof KeyError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}
