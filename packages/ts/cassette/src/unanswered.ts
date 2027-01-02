import type { Unanswered as HowFar, Unconnected } from '@nightworksio/lunarlight-http';

/**
 * A request that was not answered, as `fetch` fails one: a `TypeError`, which also says how far
 * the request got, as the http package's `Unanswered` names it in every language.
 */
export class Unanswered extends TypeError {
    override readonly name = 'Unanswered';
    readonly kind: HowFar;
    /**
     * Why no connection was made, where that is how far the request got: `other` where nothing
     * tells. Nothing for every other failure, as the http package's `HttpError` has it.
     */
    readonly unconnected: Unconnected | undefined;

    constructor(kind: HowFar, reason: string, why: Unconnected = 'other') {
        super(reason);
        this.kind = kind;
        this.unconnected = kind === 'unconnected' ? why : undefined;
    }
}
