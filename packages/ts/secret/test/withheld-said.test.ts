import {
    Message,
    Said,
    list,
    listed,
    name,
    nested,
    privately,
    publicly,
    text,
    whole,
} from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { withheldSaid, withheldTold } from '../src/index.ts';

/** A stand-in for a credential, assembled so no value that reads as one sits in this source. */
const SECRET = ['abcdef', '1234', '567890'].join('');

/** An address with a credential in it, and how it is shown. */
const ADDRESS = `https://ana:${SECRET}@indexer.example/api`;
const SHOWN = 'https://[REDACTED]@indexer.example/api';

test('a credential in an argument is withheld from what is said too', () => {
    const refused = withheldSaid(
        new Message('acme.a', `${ADDRESS} refused order 7`, [
            publicly('address', text(ADDRESS)),
            publicly('order', whole(7)),
        ]),
    );
    expect(refused.english).toBe(`${SHOWN} refused order 7`);
    expect(JSON.stringify(refused.said)).toBe(
        `{"id":"acme.a","arguments":{"address":"${SHOWN}","order":7}}`,
    );
    const texts = ['https://one.example/a', ADDRESS];
    const tried = withheldSaid(
        new Message('acme.b', `tried ${listed(texts)}`, [publicly('tried', list(texts))]),
    );
    expect(tried.english).toBe(`tried https://one.example/a and ${SHOWN}`);
    expect(JSON.stringify(tried.said)).toContain(`["https://one.example/a","${SHOWN}"]`);
    const inner = new Said('acme.inner', [publicly('address', text(ADDRESS))]);
    const within = withheldSaid(
        new Message('acme.c', `not sent: ${ADDRESS} refused`, [publicly('because', nested(inner))]),
    );
    expect(JSON.stringify(within.said)).toContain(SHOWN);
    expect(JSON.stringify(within.said)).not.toContain(SECRET);
});

test('a credential in a private argument is withheld as well', () => {
    const { said } = withheldSaid(
        new Message('acme.a', `${ADDRESS} refused`, [privately('address', text(ADDRESS))]),
    );
    expect(said.given).toEqual([privately('address', text(SHOWN))]);
});

test('two arguments that are a credential together are both withheld', () => {
    const { english, said } = withheldSaid(
        new Message('acme.a', `worker refused: api_key=${SECRET}`, [
            publicly('name', text('api_key')),
            publicly('value', text(SECRET)),
            publicly('kind', name('worker')),
        ]),
    );
    expect(english).toBe('worker refused: api_key=[REDACTED]');
    expect(said.given).toEqual([
        publicly('name', { kind: 'withheld' }),
        publicly('value', { kind: 'withheld' }),
        publicly('kind', name('worker')),
    ]);
});

test('a message with no credential is kept to the letter', () => {
    const two = 'one\r\ntwo\n';
    const kept = withheldSaid(new Message('acme.a', two, [publicly('text', text(two))]));
    expect([kept.english, kept.said.given]).toEqual([two, [publicly('text', text(two))]]);
    // With no argument, no other system said a word of it.
    const fixed = withheldSaid(new Message('acme.b', 'send api_key=yours with it'));
    expect(fixed.english).toBe('send api_key=yours with it');
    const dutch = 'stuur api_key=jouwe mee';
    expect(withheldTold(fixed.said, () => dutch)).toBe(dutch);
});

test('what is told in other words is withheld as the English is', () => {
    const { said } = withheldSaid(
        new Message('acme.a', `${SECRET} is no key`, [publicly('value', text(SECRET))]),
    );
    expect(withheldTold(said, () => `geen sleutel: api_key=${SECRET}`)).toBe(
        'geen sleutel: api_key=[REDACTED]',
    );
    expect(withheldTold(said, () => 'geen\r\nsleutel')).toBe('geen\r\nsleutel');
    expect(withheldTold(said, () => undefined)).toBeUndefined();
});
