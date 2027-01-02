import { Code } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import { Allowance, Budget, Currency, Overdrawn, Spent } from '../src/index.ts';

const CODE = Code.declared({
    code: 'ACME-2',
    status: 429,
    title: 'Budget spent',
    docs: 'Raise the budget.',
    index: 'https://acme.example/errors',
});

/** What `allowance` has spent, holds and has left. */
function tally(allowance: Allowance): [number, number, number] {
    return [allowance.spent(), allowance.held(), allowance.left()];
}

/** The refusal `work` throws. */
function overdrawn(work: () => unknown): Overdrawn {
    const error = thrown(work);
    expect(error).toBeInstanceOf(Overdrawn);
    return error as Overdrawn;
}

test('a budget limits what it is given and nothing else', () => {
    const { UNLIMITED } = Budget;
    expect([UNLIMITED.mostRequests(), UNLIMITED.mostBytes()]).toEqual([undefined, undefined]);
    const both = UNLIMITED.requests(3).bytes(10);
    expect([both.mostRequests(), both.mostBytes()]).toEqual([3, 10]);
    expect([UNLIMITED.bytes(10).mostRequests(), UNLIMITED.requests(3).mostBytes()]).toEqual([
        undefined,
        undefined,
    ]);
    // Each limit set again is the last one set, and the budget it was set on is as it was.
    expect([both.requests(5).mostRequests(), both.bytes(7).mostBytes()]).toEqual([5, 7]);
    expect([both.mostRequests(), both.mostBytes()]).toEqual([3, 10]);
    expect(() => UNLIMITED.requests(-1)).toThrow('a budget of requests is a count, not -1');
    expect(() => UNLIMITED.bytes(1.5)).toThrow('a budget of bytes is a count, not 1.5');
});

test('a limit is spent once it is reached and not before', () => {
    const budget = Budget.UNLIMITED.requests(3).bytes(10);
    const spent = (sent: number, read: number) => {
        const reached = budget.spent(sent, read);
        return reached === undefined ? undefined : [reached.kind, reached.most];
    };
    expect(spent(2, 9)).toBeUndefined();
    expect(spent(3, 0)).toEqual(['requests', 3]);
    expect(spent(0, 10)).toEqual(['bytes', 10]);
    expect(spent(4, 11)).toEqual(['requests', 3]);
    expect(
        Budget.UNLIMITED.spent(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER),
    ).toBeUndefined();
    expect(Budget.UNLIMITED.requests(0).spent(0, 0)?.kind).toBe('requests');
    expect(Budget.UNLIMITED.bytes(10).spent(Number.MAX_SAFE_INTEGER, 9)).toBeUndefined();
    expect(Budget.UNLIMITED.bytes(10).spent(0, 11)?.kind).toBe('bytes');
});

test('a spent limit names itself and its number only, and says what to do', () => {
    for (const [spent, shown] of [
        [new Spent('requests', 1), 'the budget of 1 request is spent'],
        [new Spent('requests', 200), 'the budget of 200 requests is spent'],
        [new Spent('bytes', 1), 'the budget of 1 byte is spent'],
        [new Spent('bytes', 0), 'the budget of 0 bytes is spent'],
    ] as const) {
        expect(spent.message).toBe(shown);
        expect(spent.name).toBe('Spent');
        const problem = spent.explain(CODE);
        expect(problem.what).toBe(`The request was not sent: ${shown}.`);
        expect(problem.means).toBe(
            'Nothing was sent, so nothing was changed there, and no request of this run will be.',
        );
    }
    expect(new Spent('requests', 2).explain(CODE).todo).toBe(
        'Find out what asked for so many, and raise the budget if the run needs them.',
    );
    expect(new Spent('bytes', 2).explain(CODE).todo).toBe(
        'Find out what read so much, and raise the budget if the run needs it.',
    );
});

test('a unit names one of it and many', () => {
    for (const [unit, one, many] of [
        [Currency.REQUESTS, 'request', 'requests'],
        [Currency.BYTES, 'byte', 'bytes'],
        [Currency.TOKENS, 'token', 'tokens'],
        [Currency.CHARACTERS, 'character', 'characters'],
        [new Currency('credit', 'credits'), 'credit', 'credits'],
    ] as const) {
        expect([unit.one, unit.many]).toEqual([one, many]);
        expect(unit.of(1)).toBe(one);
        for (const count of [0, 2, Number.MAX_SAFE_INTEGER]) {
            expect(unit.of(count)).toBe(many);
        }
    }
});

test('a new allowance has spent and held nothing', () => {
    const allowance = new Allowance(Currency.TOKENS, 1000);
    expect([allowance.unit, allowance.most]).toEqual([Currency.TOKENS, 1000]);
    expect(tally(allowance)).toEqual([0, 0, 1000]);
    expect(() => new Allowance(Currency.TOKENS, -1)).toThrow('an allowance is a count, not -1');
});

test('a reservation holds its estimate until it is settled', () => {
    const allowance = new Allowance(Currency.TOKENS, 1000);
    const reserved = allowance.reserve(600);
    expect(reserved.held).toBe(600);
    expect(tally(allowance)).toEqual([0, 600, 400]);
    reserved.settle(450);
    expect(tally(allowance)).toEqual([450, 0, 550]);
    // Ended once, it is ended: what follows is passed over.
    reserved.settle(900);
    reserved.release();
    reserved.drop();
    expect(tally(allowance)).toEqual([450, 0, 550]);
});

test('what is left may be reserved to the last unit and no further', () => {
    const allowance = new Allowance(Currency.TOKENS, 1000);
    const first = allowance.reserve(600);
    const refused = overdrawn(() => allowance.reserve(401));
    expect([refused.unit, refused.most, refused.asked, refused.left]).toEqual([
        Currency.TOKENS,
        1000,
        401,
        400,
    ]);
    expect(allowance.held()).toBe(600);
    const last = allowance.reserve(400);
    expect(allowance.left()).toBe(0);
    overdrawn(() => allowance.reserve(1));
    first.settle(600);
    last.settle(400);
    expect(tally(allowance)).toEqual([1000, 0, 0]);
});

test('work that came to more than its estimate is counted past the most', () => {
    const allowance = new Allowance(Currency.TOKENS, 1000);
    allowance.reserve(900).settle(1200);
    expect(tally(allowance)).toEqual([1200, 0, 0]);
    expect(overdrawn(() => allowance.reserve(1)).left).toBe(0);
    // Nothing costs nothing, spent or not.
    allowance.reserve(0).settle(0);
    expect(allowance.spent()).toBe(1200);
    expect(() => {
        allowance.reserve(0).settle(-1);
    }).toThrow('what the work came to is a count, not -1');
});

test('a released reservation costs nothing, and a dropped one its estimate', () => {
    const allowance = new Allowance(Currency.REQUESTS, 10);
    allowance.reserve(4).release();
    expect(tally(allowance)).toEqual([0, 0, 10]);
    allowance.reserve(4).drop();
    expect(tally(allowance)).toEqual([4, 0, 6]);
});

test('spending at once is refused where too little is left', () => {
    const allowance = new Allowance(Currency.CHARACTERS, 100);
    allowance.spend(60);
    expect([allowance.spent(), allowance.held()]).toEqual([60, 0]);
    const refused = overdrawn(() => {
        allowance.spend(41);
    });
    expect([refused.asked, refused.left]).toEqual([41, 40]);
    expect(allowance.spent()).toBe(60);
    allowance.spend(40);
    expect(allowance.left()).toBe(0);
    expect(() => {
        allowance.spend(0.5);
    }).toThrow('an estimate is a count, not 0.5');
});

test('what is counted is spent whatever is left, and held at the most a count holds', () => {
    const allowance = new Allowance(Currency.BYTES, 100);
    allowance.count(70);
    allowance.count(70);
    expect([allowance.spent(), allowance.left()]).toEqual([140, 0]);
    allowance.count(Number.MAX_SAFE_INTEGER);
    expect(allowance.spent()).toBe(Number.MAX_SAFE_INTEGER);
    expect(overdrawn(() => allowance.reserve(1)).left).toBe(0);
    expect(() => {
        allowance.count(-2);
    }).toThrow('an amount is a count, not -2');
});

test('reservations out at once hold no more than is left', () => {
    const allowance = new Allowance(Currency.REQUESTS, Number.MAX_SAFE_INTEGER);
    const first = allowance.reserve(Number.MAX_SAFE_INTEGER);
    overdrawn(() => allowance.reserve(1));
    first.release();
    expect(allowance.left()).toBe(Number.MAX_SAFE_INTEGER);
});

test('a refusal names the unit and the numbers alone, and says what to do', () => {
    for (const [refused, shown] of [
        [
            new Overdrawn(Currency.TOKENS, 1000, 600, 400),
            'the allowance of 1000 tokens cannot pay for 600 more tokens: 400 are left',
        ],
        [
            new Overdrawn(Currency.REQUESTS, 1, 1, 0),
            'the allowance of 1 request cannot pay for 1 more request: 0 are left',
        ],
        [
            new Overdrawn(Currency.BYTES, 2, 2, 1),
            'the allowance of 2 bytes cannot pay for 2 more bytes: 1 is left',
        ],
    ] as const) {
        expect(refused.message).toBe(shown);
        expect([refused.kind, refused.name]).toEqual(['overdrawn', 'Overdrawn']);
        const problem = refused.explain(CODE);
        expect([problem.what, problem.means, problem.todo]).toEqual([
            `The work was not started: ${shown}.`,
            'Nothing was spent on it, and what the run spent before stays spent.',
            'Find out what spent so much, and raise the allowance if the run needs it.',
        ]);
    }
});
