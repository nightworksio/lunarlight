// The module `lunarlight-catalog` writes in TypeScript of a catalog that holds every shape a message
// is written as, `messages.ts` beside this file, says what the Rust of the same catalog says.
import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { type Decimal, type Instant, decimal, instant } from '../src/index.ts';
import * as messages from './messages.ts';

const because = messages.plainClosed();
const price: Decimal = decimal('1.50') ?? { kind: 'decimal', value: '' };
const at: Instant = instant('2026-01-02T15:04:06Z') ?? { kind: 'instant', value: '' };
const said = [
    because,
    messages.plainLiteral(),
    messages.valueWords('t', '"q"\n', ['a', 'b', 'c'], 'acme', because),
    messages.valueNumbers(1234, 5678n, price, at, 1500, 1),
    messages.valueBraces('{t}', '`'),
    messages.valueAlone('$&'),
    messages.valueDigits(1000),
    messages.valueBecause(because),
    messages.valuePhrase('wait for an operator'),
    messages.valueJoined(1000),
    messages.choiceFiles(0),
    messages.choiceFiles(1n),
    messages.choiceFiles(1000),
    messages.choiceSent('stripe', 1),
    messages.choiceSent('stripe', 1000),
    messages.choiceSent('acme', 1),
    messages.choiceSent('acme', 1000n),
    messages.choiceText(''),
    messages.choiceText('x'),
    messages.toldClosed(),
    messages.toldBecause('The order', messages.toldClosed()),
    messages.toldAgain(messages.toldClosed()),
];

test('each message says the English the Rust crate does, under its id', () => {
    const kept = (name: string) => source(`crates/lunarlight-catalog/tests/generated/${name}`);
    expect(said.map((one) => `${one.english}\n`).join('')).toBe(kept('english.txt'));
    expect(said.map((one) => `${JSON.stringify(one.said)}\n`).join('')).toBe(kept('said.txt'));
    expect([messages.behindFirst(), messages.behindBothSecond()].map(String)).toEqual([
        'behind one',
        'behind both',
    ]);
});
