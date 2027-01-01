// What a source of an app's tokens prints: what it is by its name, and which app's.
import { inspect } from 'node:util';

import { PrivateKey } from '@nightworksio/lunarlight-crypto';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { Api, App } from '../src/index.ts';

test('the tokens of an app and how they are made print by their names', () => {
    const named = vectorsOf('forge').find(({ path }) => path === 'app/jwt/client-id.json');
    const { key } = named?.input as { key: { pkcs1: string } };
    const own = PrivateKey.fromPkcs1(SecretBytes.of(fromBase64(key.pkcs1) ?? new Uint8Array()));
    const made = Api.github().minting(App.of('Iv1'), own, { id: 7 });
    const tokens = made.through(
        () => ({ status: 500, headers: [], body: '' }),
        () => Promise.resolve(new Uint8Array()),
        { now: () => new Date(0) },
    );
    expect(inspect(made)).toMatch(/^Minting \{/u);
    expect(inspect(tokens)).toMatch(/^InstallationTokens \{/u);
});
