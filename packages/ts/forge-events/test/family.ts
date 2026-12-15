// The family of cases this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: every webhook delivery, the kind `event/` whole.

import type { Family } from '../../forge/test/families.ts';

/** The webhook deliveries: the kind of case this package answers whole. */
export const events: Family = {
    name: 'events',
    words: [],
    calls: [],
    done: true,
    kinds: ['event'],
};
