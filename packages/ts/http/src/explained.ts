// What the error of any client of a service explains itself with, the same whatever service answered,
// as the Rust crate's `ServiceAnswer` says it: which service it was is the problem's detail to say.

import type { Sentence } from '@nightworksio/lunarlight-said';

import {
    explainedServiceUnansweredMeans,
    explainedServiceUnansweredTodo,
    explainedServiceUnansweredWhat,
    explainedServiceUnasked,
    explainedServiceUnreadTodo,
    explainedServiceUnreadWhat,
    explainedServiceUnused,
} from './messages.ts';

/** What it means that a request was refused before it was sent. */
export function explainedUnasked(): Sentence {
    return explainedServiceUnasked();
}

/** What it means that a service's answer is refused. */
export function explainedUnused(): Sentence {
    return explainedServiceUnused();
}

/** That nothing answered: what happened, what it means and what to do. */
export function explainedUnanswered(): [Sentence, Sentence, Sentence] {
    return [
        explainedServiceUnansweredWhat(),
        explainedServiceUnansweredMeans(),
        explainedServiceUnansweredTodo(),
    ];
}

/** That a service's answer is not what its API writes: what happened, what it means and what to do. */
export function explainedUnread(): [Sentence, Sentence, Sentence] {
    return [explainedServiceUnreadWhat(), explainedServiceUnused(), explainedServiceUnreadTodo()];
}
