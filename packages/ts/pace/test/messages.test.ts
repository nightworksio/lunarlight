// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Sentence } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { Currency, Overdrawn } from '../src/allowance.ts';
import { Tripped } from '../src/breaking.ts';
import { Spent } from '../src/budget.ts';
import { KeptError } from '../src/kept.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Sentence('acme.within', 'within');

test.each([
    [
        messages.budgetRequests(1),
        'the budget of 1 request is spent',
        'pace.budget.requests',
        { most: 1 },
    ],
    [
        messages.budgetRequests(7),
        'the budget of 7 requests is spent',
        'pace.budget.requests',
        { most: 7 },
    ],
    [messages.budgetBytes(1), 'the budget of 1 byte is spent', 'pace.budget.bytes', { most: 1 }],
    [messages.budgetBytes(7), 'the budget of 7 bytes is spent', 'pace.budget.bytes', { most: 7 }],
    [
        messages.allowanceOverdrawn(2, 'x-most_unit', 3, 'x-asked_unit', 1),
        'the allowance of 2 x-most_unit cannot pay for 3 more x-asked_unit: 1 is left',
        'pace.allowance.overdrawn',
        { most: 2, most_unit: 'x-most_unit', asked: 3, asked_unit: 'x-asked_unit', left: 1 },
    ],
    [
        messages.allowanceOverdrawn(2, 'x-most_unit', 3, 'x-asked_unit', 7),
        'the allowance of 2 x-most_unit cannot pay for 3 more x-asked_unit: 7 are left',
        'pace.allowance.overdrawn',
        { most: 2, most_unit: 'x-most_unit', asked: 3, asked_unit: 'x-asked_unit', left: 7 },
    ],
    [
        messages.breakerOpen('x-until'),
        'the breaker is open until x-until',
        'pace.breaker.open',
        { until: 'x-until' },
    ],
    [
        messages.breakerTrying('x-until'),
        'the breaker is half-open, and another request is its trial until x-until',
        'pace.breaker.trying',
        { until: 'x-until' },
    ],
    [
        messages.breakerUnkept(within),
        "the breaker's state could not be kept: within",
        'pace.breaker.unkept',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [messages.breakerStore('x-reason'), 'x-reason', 'pace.breaker.store', { reason: null }],
    [messages.workFailed('x-reason'), 'x-reason', 'pace.work.failed', { reason: null }],
    [
        messages.workSpent(2, 3, 'x-reason'),
        'its last try, 2 of 3, failed: x-reason',
        'pace.work.spent',
        { attempt: 2, most: 3, reason: null },
    ],
    [
        messages.workTooLong(2, 3, 'x-reason'),
        'it asked to wait 2s, longer than the 3s it may wait: x-reason',
        'pace.work.too_long',
        { after: 2, longest: 3, reason: null },
    ],
    [
        messages.workTooLongMillis(2, 3, 'x-reason'),
        'it asked to wait 2ms, longer than the 3ms it may wait: x-reason',
        'pace.work.too_long_millis',
        { after: 2, longest: 3, reason: null },
    ],
    [
        messages.explainedBudgetWhat(within),
        'The request was not sent: within.',
        'pace.explained.budget.what',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.explainedBudgetMeans(),
        'Nothing was sent, so nothing was changed there, and no request of this run will be.',
        'pace.explained.budget.means',
        {},
    ],
    [
        messages.explainedBudgetRequestsTodo(),
        'Find out what asked for so many, and raise the budget if the run needs them.',
        'pace.explained.budget.requests.todo',
        {},
    ],
    [
        messages.explainedBudgetBytesTodo(),
        'Find out what read so much, and raise the budget if the run needs it.',
        'pace.explained.budget.bytes.todo',
        {},
    ],
    [
        messages.explainedAllowanceWhat(within),
        'The work was not started: within.',
        'pace.explained.allowance.what',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.explainedAllowanceMeans(),
        'Nothing was spent on it, and what the run spent before stays spent.',
        'pace.explained.allowance.means',
        {},
    ],
    [
        messages.explainedAllowanceTodo(),
        'Find out what spent so much, and raise the allowance if the run needs it.',
        'pace.explained.allowance.todo',
        {},
    ],
    [
        messages.explainedOpenWhat(),
        'The request was not sent: the service failed too often, and is not asked for a while.',
        'pace.explained.open.what',
        {},
    ],
    [
        messages.explainedOpenTodo(),
        'Wait until the pause is over; a request then is let through to try the service.',
        'pace.explained.open.todo',
        {},
    ],
    [
        messages.explainedTryingWhat(),
        'The request was not sent: another request is trying whether the service is back.',
        'pace.explained.trying.what',
        {},
    ],
    [
        messages.explainedTryingTodo(),
        "Wait for that request's answer, and ask again.",
        'pace.explained.trying.todo',
        {},
    ],
    [
        messages.explainedUnkeptWhat(),
        "The request was not sent: the breaker's state could not be read or written.",
        'pace.explained.unkept.what',
        {},
    ],
    [
        messages.explainedUnkeptTodo(),
        'Check the store the breaker is kept in: until it answers, no request goes through it.',
        'pace.explained.unkept.todo',
        {},
    ],
    [
        messages.explainedBreakerMeans(),
        'Nothing was sent, so nothing was changed there.',
        'pace.explained.breaker.means',
        {},
    ],
    [
        messages.explainedStoreWhat(),
        'The store the breaker is kept in did not answer.',
        'pace.explained.store.what',
        {},
    ],
    [
        messages.explainedStoreMeans(),
        'Whether the service may be asked is not known, so no request goes through the breaker.',
        'pace.explained.store.means',
        {},
    ],
    [
        messages.explainedStoreTodo(),
        'Check the store the breaker is kept in.',
        'pace.explained.store.todo',
        {},
    ],
    [messages.explainedWorkWhat(), 'A piece of work was not done.', 'pace.explained.work.what', {}],
    [
        messages.explainedWorkAgain(),
        'It is tried again after its wait, and given up after its last try.',
        'pace.explained.work.again',
        {},
    ],
    [
        messages.explainedWorkNever(),
        'It is given up at once, as trying again would only fail again.',
        'pace.explained.work.never',
        {},
    ],
    [
        messages.explainedWorkTodo(),
        'Read why in the detail, and mend what the work needs.',
        'pace.explained.work.todo',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(new Spent('bytes', 1).said.id).toBe('pace.budget.bytes');
    expect(JSON.stringify(new Overdrawn(Currency.TOKENS, 5, 3, 1).said)).toBe(
        '{"id":"pace.allowance.overdrawn","arguments":{"most":5,"most_unit":"tokens","asked":3,"asked_unit":"tokens","left":1}}',
    );
    expect(JSON.stringify(new Tripped('open', 0).said)).toBe(
        '{"id":"pace.breaker.open","arguments":{"until":"1970-01-01T00:00:00Z"}}',
    );
    // What a store said may name where it is.
    expect(JSON.stringify(Tripped.unkept(new KeptError('down')).said)).toBe(
        '{"id":"pace.breaker.unkept","arguments":{"reason":{"id":"pace.breaker.store","arguments":{"reason":null}}}}',
    );
});
