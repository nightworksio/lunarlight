import type { Unanswered as HowFar } from '@nightworksio/lunarlight-http';

/**
 * A request that was not answered, as `fetch` fails one: a `TypeError`, which also says how far
 * the request got, as the http package's `Unanswered` names it in every language.
 */
export class Unanswered extends TypeError {
    override readonly name = 'Unanswered';
    readonly kind: HowFar;

    constructor(kind: HowFar, reason: string) {
        super(reason);
        this.kind = kind;
    }
}
