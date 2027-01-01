// Which refusal a chain is given where several roots bear the name its last certificate was issued
// under: what the one that signed it says, whatever is not known of the others.
import { expect, test } from 'vitest';

import { BOOLEAN, INTEGER, OCTET_STRING, SEQUENCE, write } from '../src/der.ts';
import { CryptoError, PublicKey, x509 } from '../src/index.ts';
import { AUTHORITY, certificate, key, oid, verify } from './certificates.ts';

const MOMENT = new Date('2027-01-15T08:00:00Z');

test('a root that refuses a chain it signed is heard over one nobody checks the algorithm of', async () => {
    // The root allows no authority below it, and the chain has one.
    const alone = write(
        SEQUENCE,
        oid('2.5.29.19'),
        write(
            OCTET_STRING,
            write(SEQUENCE, write(BOOLEAN, Uint8Array.of(0xff)), write(INTEGER, Uint8Array.of(0))),
        ),
    );
    const root = (own: ReturnType<typeof key>, constraints: typeof AUTHORITY) =>
        x509.Certificate.read(certificate('Root', own, 'Root', own, [constraints]));
    const signer = root(key(1), alone);
    const unchecked = root(key(4), AUTHORITY);
    const chain = [
        x509.Certificate.read(certificate('leaf.example', key(3), 'Authority', key(2))),
        x509.Certificate.read(certificate('Authority', key(2), 'Root', key(1), [AUTHORITY])),
    ];
    const partly: typeof verify = (algorithm, by, message, signature) =>
        by instanceof PublicKey && by.equals(key(4))
            ? Promise.reject(new CryptoError('unsupported', undefined, algorithm))
            : verify(algorithm, by, message, signature);
    const refused = async (...roots: x509.Certificate[]) => {
        try {
            await new x509.Check(roots, MOMENT).verify(partly, chain);
            return 'held';
        } catch (error) {
            return (error as x509.ChainError).kind;
        }
    };
    expect(await refused(signer)).toBe('path_too_long');
    expect(await refused(unchecked)).toBe('unsupported_algorithm');
    expect(await refused(signer, unchecked)).toBe('path_too_long');
    expect(await refused(unchecked, signer)).toBe('path_too_long');
});

test('an authority allows no more authorities below it than it says', async () => {
    const limited = (longest: number) =>
        write(
            SEQUENCE,
            oid('2.5.29.19'),
            write(
                OCTET_STRING,
                write(
                    SEQUENCE,
                    write(BOOLEAN, Uint8Array.of(0xff)),
                    write(INTEGER, Uint8Array.of(longest)),
                ),
            ),
        );
    const anchor = x509.Certificate.read(certificate('Root', key(1), 'Root', key(1), [AUTHORITY]));
    const held = async (longest: number): Promise<string> => {
        const chain = [
            x509.Certificate.read(certificate('leaf.example', key(4), 'Lower', key(3))),
            x509.Certificate.read(certificate('Lower', key(3), 'Upper', key(2), [AUTHORITY])),
            x509.Certificate.read(certificate('Upper', key(2), 'Root', key(1), [limited(longest)])),
        ];
        try {
            await new x509.Check([anchor], MOMENT).verify(verify, chain);
            return 'held';
        } catch (error) {
            return (error as x509.ChainError).kind;
        }
    };
    expect([await held(0), await held(1)]).toEqual(['path_too_long', 'held']);
});
