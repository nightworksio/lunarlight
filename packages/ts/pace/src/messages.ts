// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A run is a piece of work of a program that sends many requests. Its budget is how many it may send. */
export function budgetRequests(most: number | bigint): said.Sentence {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Sentence('pace.budget.requests', 'the budget of 1 request is spent', given);
    }
    return new said.Sentence('pace.budget.requests', `the budget of ${most} requests is spent`, given);
}

/** A run is a piece of work of a program that sends many requests. Its budget is how many bytes of answers it may read. */
export function budgetBytes(most: number | bigint): said.Sentence {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Sentence('pace.budget.bytes', 'the budget of 1 byte is spent', given);
    }
    return new said.Sentence('pace.budget.bytes', `the budget of ${most} bytes is spent`, given);
}

/** An allowance is what a run may spend, such as 1000 tokens. Each unit is a word of the application for what is counted, such as token or tokens, as its number asks for. */
export function allowanceOverdrawn(most: number | bigint, mostUnit: string, asked: number | bigint, askedUnit: string, left: number | bigint): said.Sentence {
    const given = [
        said.publicly('most', said.whole(most)),
        said.publicly('most_unit', said.text(mostUnit)),
        said.publicly('asked', said.whole(asked)),
        said.publicly('asked_unit', said.text(askedUnit)),
        said.publicly('left', said.whole(left)),
    ];
    if (String(left) === '1') {
        return new said.Sentence('pace.allowance.overdrawn', `the allowance of ${most} ${mostUnit} cannot pay for ${asked} more ${askedUnit}: 1 is left`, given);
    }
    return new said.Sentence('pace.allowance.overdrawn', `the allowance of ${most} ${mostUnit} cannot pay for ${asked} more ${askedUnit}: ${left} are left`, given);
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Until is a moment, such as 2026-01-02T15:04:06Z. */
export function breakerOpen(until: string): said.Message {
    return new said.Message('pace.breaker.open', `the breaker is open until ${until}`, [
        said.publicly('until', said.text(until)),
    ]);
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. It is half-open while that one is out. Until is a moment, such as 2026-01-02T15:04:06Z. */
export function breakerTrying(until: string): said.Message {
    return new said.Message('pace.breaker.trying', `the breaker is half-open, and another request is its trial until ${until}`, [
        said.publicly('until', said.text(until)),
    ]);
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store, and the reason is what the store said. */
export function breakerUnkept(reason: said.Message): said.Message {
    return new said.Message('pace.breaker.unkept', `the breaker's state could not be kept: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store, and the reason is what the store said, in English. */
export function breakerStore(reason: string): said.Message {
    return new said.Message('pace.breaker.store', reason, [
        said.privately('reason', said.text(reason)),
    ]);
}

/** The work is one a program tries again where it fails. The reason is what the application or a service said, in English. */
export function workFailed(reason: string): said.Message {
    return new said.Message('pace.work.failed', reason, [
        said.privately('reason', said.text(reason)),
    ]);
}

/** The work is one a program tries again where it fails. The first number is that of the try and the second how many there are at most. The reason is what the application or a service said, in English. */
export function workSpent(attempt: number | bigint, most: number | bigint, reason: string): said.Message {
    return new said.Message('pace.work.spent', `its last try, ${attempt} of ${most}, failed: ${reason}`, [
        said.publicly('attempt', said.whole(attempt)),
        said.publicly('most', said.whole(most)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The work is one a program tries again where it fails. The numbers are seconds. The reason is what the application or a service said, in English. */
export function workTooLong(after: number | bigint, longest: number | bigint, reason: string): said.Message {
    return new said.Message('pace.work.too_long', `it asked to wait ${after}s, longer than the ${longest}s it may wait: ${reason}`, [
        said.publicly('after', said.whole(after)),
        said.publicly('longest', said.whole(longest)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The work is one a program tries again where it fails. The numbers are milliseconds. The reason is what the application or a service said, in English. */
export function workTooLongMillis(after: number | bigint, longest: number | bigint, reason: string): said.Message {
    return new said.Message('pace.work.too_long_millis', `it asked to wait ${after}ms, longer than the ${longest}ms it may wait: ${reason}`, [
        said.publicly('after', said.whole(after)),
        said.publicly('longest', said.whole(longest)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** A run is a piece of work of a program that sends many requests. The reason is one of the messages under `budget`. */
export function explainedBudgetWhat(reason: said.Sentence): said.Sentence {
    return new said.Sentence('pace.explained.budget.what', `The request was not sent: ${reason.english}.`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A run is a piece of work of a program that sends many requests. */
export function explainedBudgetMeans(): said.Sentence {
    return new said.Sentence('pace.explained.budget.means', 'Nothing was sent, so nothing was changed there, and no request of this run will be.');
}

/** A run is a piece of work of a program that sends many requests. Its budget is how many it may send. */
export function explainedBudgetRequestsTodo(): said.Sentence {
    return new said.Sentence('pace.explained.budget.requests.todo', 'Find out what asked for so many, and raise the budget if the run needs them.');
}

/** A run is a piece of work of a program that sends many requests. Its budget is how many bytes of answers it may read. */
export function explainedBudgetBytesTodo(): said.Sentence {
    return new said.Sentence('pace.explained.budget.bytes.todo', 'Find out what read so much, and raise the budget if the run needs it.');
}

/** The reason is the message `allowance.overdrawn`. */
export function explainedAllowanceWhat(reason: said.Sentence): said.Sentence {
    return new said.Sentence('pace.explained.allowance.what', `The work was not started: ${reason.english}.`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A run is a piece of work of a program that sends many requests. */
export function explainedAllowanceMeans(): said.Sentence {
    return new said.Sentence('pace.explained.allowance.means', 'Nothing was spent on it, and what the run spent before stays spent.');
}

/** An allowance is what a run may spend, such as 1000 tokens. */
export function explainedAllowanceTodo(): said.Sentence {
    return new said.Sentence('pace.explained.allowance.todo', 'Find out what spent so much, and raise the allowance if the run needs it.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedOpenWhat(): said.Sentence {
    return new said.Sentence('pace.explained.open.what', 'The request was not sent: the service failed too often, and is not asked for a while.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedOpenTodo(): said.Sentence {
    return new said.Sentence('pace.explained.open.todo', 'Wait until the pause is over; a request then is let through to try the service.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedTryingWhat(): said.Sentence {
    return new said.Sentence('pace.explained.trying.what', 'The request was not sent: another request is trying whether the service is back.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedTryingTodo(): said.Sentence {
    return new said.Sentence('pace.explained.trying.todo', "Wait for that request's answer, and ask again.");
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedUnkeptWhat(): said.Sentence {
    return new said.Sentence('pace.explained.unkept.what', "The request was not sent: the breaker's state could not be read or written.");
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store. */
export function explainedUnkeptTodo(): said.Sentence {
    return new said.Sentence('pace.explained.unkept.todo', 'Check the store the breaker is kept in: until it answers, no request goes through it.');
}

/** It is said of a request that was not sent to a service. */
export function explainedBreakerMeans(): said.Sentence {
    return new said.Sentence('pace.explained.breaker.means', 'Nothing was sent, so nothing was changed there.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store. */
export function explainedStoreWhat(): said.Sentence {
    return new said.Sentence('pace.explained.store.what', 'The store the breaker is kept in did not answer.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. */
export function explainedStoreMeans(): said.Sentence {
    return new said.Sentence('pace.explained.store.means', 'Whether the service may be asked is not known, so no request goes through the breaker.');
}

/** A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store. */
export function explainedStoreTodo(): said.Sentence {
    return new said.Sentence('pace.explained.store.todo', 'Check the store the breaker is kept in.');
}

/** The work is one a program tries again where it fails. */
export function explainedWorkWhat(): said.Sentence {
    return new said.Sentence('pace.explained.work.what', 'A piece of work was not done.');
}

/** The work is one a program tries again where it fails. */
export function explainedWorkAgain(): said.Sentence {
    return new said.Sentence('pace.explained.work.again', 'It is tried again after its wait, and given up after its last try.');
}

/** The work is one a program tries again where it fails. */
export function explainedWorkNever(): said.Sentence {
    return new said.Sentence('pace.explained.work.never', 'It is given up at once, as trying again would only fail again.');
}

/** The detail is a sentence that is shown beside this one. */
export function explainedWorkTodo(): said.Sentence {
    return new said.Sentence('pace.explained.work.todo', 'Read why in the detail, and mend what the work needs.');
}
