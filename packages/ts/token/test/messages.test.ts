// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.refusedMalformed(),
        'the token is not written as a token is',
        'token.refused.malformed',
        {},
    ],
    [
        messages.refusedUnknownKey(),
        'the token names a key that is not held',
        'token.refused.unknown_key',
        {},
    ],
    [
        messages.refusedWrongAlgorithm(),
        'the token asks to be checked otherwise than its key is',
        'token.refused.wrong_algorithm',
        {},
    ],
    [
        messages.refusedBadSignature(),
        "the token's signature does not hold",
        'token.refused.bad_signature',
        {},
    ],
    [
        messages.refusedWrongPurpose(),
        'the token was made for another purpose',
        'token.refused.wrong_purpose',
        {},
    ],
    [
        messages.refusedWrongIssuer(),
        'the token was made by another issuer',
        'token.refused.wrong_issuer',
        {},
    ],
    [
        messages.refusedWrongAudience(),
        'the token is for another audience',
        'token.refused.wrong_audience',
        {},
    ],
    [
        messages.refusedNotYetValid(),
        'the token is not valid yet',
        'token.refused.not_yet_valid',
        {},
    ],
    [messages.refusedExpired(), 'the token has expired', 'token.refused.expired', {}],
    [messages.refusedAlreadyUsed(), 'the token was used before', 'token.refused.already_used', {}],
    [
        messages.unmadeBadKeyId(2),
        'a key id is not 1 to 2 ASCII letters, digits, `-` and `_`, or names two keys',
        'token.unmade.bad_key_id',
        { most: 2 },
    ],
    [
        messages.unmadeWeakKey(2),
        'a shared key is shorter than the 2 bytes a token is signed with',
        'token.unmade.weak_key',
        { fewest: 2 },
    ],
    [messages.unmadeWrongKey(), 'the key is not an Ed25519 key', 'token.unmade.wrong_key', {}],
    [
        messages.unmadeBadPurpose(2),
        'the purpose is not 1 to 2 ASCII letters, digits, `-` and `_`, or is a standard type of JWT',
        'token.unmade.bad_purpose',
        { most: 2 },
    ],
    [
        messages.unmadeBadLasts(2),
        'a token lasts from a second to 2 seconds',
        'token.unmade.bad_lasts',
        { most: 2 },
    ],
    [
        messages.unmadeBadSubject(2),
        'the subject is empty, or longer than 2 bytes',
        'token.unmade.bad_subject',
        { most: 2 },
    ],
    [
        messages.unmadeBadIssuer(2),
        'the issuer is empty, or longer than 2 bytes',
        'token.unmade.bad_issuer',
        { most: 2 },
    ],
    [
        messages.unmadeBadAudience(2),
        'the audience is empty, or longer than 2 bytes',
        'token.unmade.bad_audience',
        { most: 2 },
    ],
    [
        messages.unmadeBadTime(),
        'the clock reads a time no token is written at',
        'token.unmade.bad_time',
        {},
    ],
    [
        messages.unmadeBadHash(),
        'a kept hash is not `sha256:` and 64 lowercase hex digits',
        'token.unmade.bad_hash',
        {},
    ],
    [
        messages.unmadeBadDigits(2, 3, 4, 5),
        'a code has 2 to 3 digits, and a TOTP code 4 to 5',
        'token.unmade.bad_digits',
        { fewest: 2, most: 3, totp_fewest: 4, totp_most: 5 },
    ],
    [
        messages.unmadeBadCode(),
        'the code is not as many ASCII digits as the codes have',
        'token.unmade.bad_code',
        {},
    ],
    [
        messages.unmadeBadKept(),
        'a kept code is not `hmac-sha256:` and 64 lowercase hex digits',
        'token.unmade.bad_kept',
        {},
    ],
    [
        messages.unmadeBadSecret(2, 3),
        'a TOTP secret is not base32 of 2 to 3 bytes',
        'token.unmade.bad_secret',
        { fewest: 2, most: 3 },
    ],
    [
        messages.unmadeBadStep(2),
        'a TOTP step is not a whole number from 0 to 2',
        'token.unmade.bad_step',
        { most: 2 },
    ],
    [
        messages.unmadeBadLabel(2),
        "an authenticator app's issuer or account is empty, longer than 2 bytes, or holds a `:`",
        'token.unmade.bad_label',
        { most: 2 },
    ],
    [
        messages.unmadeCrypto(),
        'the key could not sign or check the token',
        'token.unmade.crypto',
        {},
    ],
    [messages.unmadeUnrandom(), 'no random bytes could be drawn', 'token.unmade.unrandom', {}],
    [
        messages.thrownCrypto('r1'),
        'the key could not sign or check the token: r1',
        'token.thrown.crypto',
        { reason: null },
    ],
    [
        messages.thrownCryptoNamed('e1', within),
        'the key could not sign or check the token: e1: within',
        'token.thrown.crypto_named',
        { error: 'e1', reason: null },
    ],
    [
        messages.thrownUnrandom('r1'),
        'no random bytes could be drawn: r1',
        'token.thrown.unrandom',
        { reason: null },
    ],
    [
        messages.explainedRefusedWhat(),
        'The token is not accepted.',
        'token.explained.refused.what',
        {},
    ],
    [
        messages.explainedRefusedMeans(),
        'Whoever presented it is not let in, and nothing it opens was done.',
        'token.explained.refused.means',
        {},
    ],
    [
        messages.explainedRefusedTodo(),
        'Ask for a new link or token, and use it once, as it was sent and before it expires.',
        'token.explained.refused.todo',
        {},
    ],
    [messages.explainedUnmade(), 'No token was made or read.', 'token.explained.unmade', {}],
    [
        messages.explainedKeyWhat(),
        'A key is not one tokens are signed or read with.',
        'token.explained.key.what',
        {},
    ],
    [
        messages.explainedKeyTodo(),
        'Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key.',
        'token.explained.key.todo',
        {},
    ],
    [
        messages.explainedCarriedWhat(),
        'What a token was asked to carry is outside what a token carries.',
        'token.explained.carried.what',
        {},
    ],
    [
        messages.explainedCarriedTodo(),
        'Name the purpose by 1 to 64 letters, digits, `-` and `_`, and not as a standard type of JWT such as `at`, let it last from a second to 400 days, and keep a subject, an issuer and an audience from 1 to 128 bytes.',
        'token.explained.carried.todo',
        {},
    ],
    [
        messages.explainedTimeWhat(),
        'The clock reads a time no token is written at.',
        'token.explained.time.what',
        {},
    ],
    [messages.explainedTimeTodo(), "Check the host's clock.", 'token.explained.time.todo', {}],
    [
        messages.explainedHashWhat(),
        'A kept hash of a token is not written as one.',
        'token.explained.hash.what',
        {},
    ],
    [
        messages.explainedHashTodo(),
        "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.",
        'token.explained.hash.todo',
        {},
    ],
    [
        messages.explainedCodeWhat(),
        'A one-time code is not written as one.',
        'token.explained.code.what',
        {},
    ],
    [
        messages.explainedCodeTodo(),
        'Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote.',
        'token.explained.code.todo',
        {},
    ],
    [
        messages.explainedSecretWhat(),
        'A TOTP secret is not written as one.',
        'token.explained.secret.what',
        {},
    ],
    [
        messages.explainedSecretTodo(),
        'Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes.',
        'token.explained.secret.todo',
        {},
    ],
    [
        messages.explainedStepWhat(),
        'A TOTP step is not one a code is worked out at.',
        'token.explained.step.what',
        {},
    ],
    [
        messages.explainedStepTodo(),
        'Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered.',
        'token.explained.step.todo',
        {},
    ],
    [
        messages.explainedLabelWhat(),
        'An authenticator app cannot list a code under the name it was given.',
        'token.explained.label.what',
        {},
    ],
    [
        messages.explainedLabelTodo(),
        'Name the application and the account by 1 to 128 bytes each, with no `:` in either.',
        'token.explained.label.todo',
        {},
    ],
    [
        messages.explainedCryptoWhat(),
        'The key could not sign or check a token here.',
        'token.explained.crypto.what',
        {},
    ],
    [
        messages.explainedCryptoTodo(),
        'Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.',
        'token.explained.crypto.todo',
        {},
    ],
    [
        messages.explainedUnrandomWhat(),
        'No random bytes could be drawn.',
        'token.explained.unrandom.what',
        {},
    ],
    [
        messages.explainedUnrandomTodo(),
        'Check that the host has a source of random bytes; no token is made from a weaker one.',
        'token.explained.unrandom.todo',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
