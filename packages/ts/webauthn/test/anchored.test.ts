// Metadata checked to roots that are trusted by their name and key: whichever of several it reaches,
// and a certificate that is its own root.
import { x509 } from '@nightworksio/lunarlight-crypto';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { type MetadataError, MetadataService } from '../src/index.ts';
import { ROOT, fromHex, input } from './make.ts';

/** What the metadata of the vector `name` is, checked to its roots and to `others`. */
async function checked(name: string, ...others: x509.Certificate[]): Promise<string> {
    const given = input(`metadata/${name}-trusted-by-name-and-key`);
    const roots = (given['roots'] as string[]).map((der) =>
        x509.Certificate.read(fromBase64(der) ?? new Uint8Array()),
    );
    const service = new MetadataService(
        SecretText.of('https://mds.example/'),
        String(given['signer']),
        [...roots, ...others],
        { anchor: 'name_and_key' },
    );
    const now = new Date(Number(given['now']) * 1000);
    try {
        await service.check(String(given['metadata']), 'unchecked', undefined, now);
        return 'held';
    } catch (error) {
        const { kind, chain } = error as MetadataError;
        return `${kind}: ${String(chain?.kind)}`;
    }
}

test('a chain holds under the one of several roots whose name and key it reaches', async () => {
    const other = x509.Certificate.read(fromHex(ROOT));
    expect(await checked('through-the-root-to-an-older-one', other)).toBe('held');
});

test('a service whose certificate is a root itself is refused for the chain it has', async () => {
    expect(await checked('signed-by-the-root-itself')).not.toBe('held');
    expect(await checked('signed-by-the-root-itself')).not.toBe('chain: empty');
});
