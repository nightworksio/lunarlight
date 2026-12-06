import * as secret from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { REDACTED, Secret, SecretText } from '../src/index.ts';

test('a doctor hands out the secret package’s types, so a secret made for one is one for both', () => {
    expect([REDACTED, Secret, SecretText]).toEqual([
        secret.REDACTED,
        secret.Secret,
        secret.SecretText,
    ]);
    expect(Secret).toBe(secret.Secret);
    expect(SecretText).toBe(secret.SecretText);
});
