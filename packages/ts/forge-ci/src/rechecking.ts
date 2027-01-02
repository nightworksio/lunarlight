// A commit's checks asked again by the validators each page of their listings was answered with,
// which reads them again only where one changed.

import {
    type Check,
    type Checking,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    Listed,
    type Listing,
    type Relisted,
    type Relisting,
    type Send,
    type Step,
    type Validators,
} from '@nightworksio/lunarlight-forge';
import { run } from '@nightworksio/lunarlight-http';

/**
 * The validators each page of a commit's checks was answered with: those of GitHub's check runs,
 * and those of the statuses, each the first page's first, kept apart as each is a listing of its
 * own.
 */
export class CheckValidators {
    readonly #runs: readonly Validators[];
    readonly #statuses: readonly Validators[];

    /**
     * The validators of the pages of the check runs `runs`, none where the forge lists no check
     * runs, and of the statuses `statuses`.
     */
    constructor(runs: readonly Validators[] = [], statuses: readonly Validators[] = []) {
        this.#runs = [...runs];
        this.#statuses = [...statuses];
    }

    /** Those of the pages of GitHub's check runs. */
    runs(): readonly Validators[] {
        return this.#runs;
    }

    /** Those of the pages of the statuses. */
    statuses(): readonly Validators[] {
        return this.#statuses;
    }
}

/**
 * What a commit's checks asked again found: `unchanged` where no page of either listing changed and
 * none was added, so the checks the caller kept are the commit's checks; or every check, read again
 * as `Checking` finds them, with the validators of each page read, for the next time they are
 * asked.
 */
export type Rechecked =
    'unchanged' | { readonly listed: Listed<Check>; readonly validators: CheckValidators };

/**
 * Which listing is asked: GitHub's check runs or the statuses, each by its validators, or whatever
 * it holds, as the other changed.
 */
type Asking = 'runs' | 'statuses' | 'statusesWhole' | 'runsWhole';

/** A listing that read nothing, as the statuses after GitHub's check runs do where there are none. */
const NOTHING: Relisted<Check> = { listed: new Listed<Check>([], true), validators: [] };

/**
 * The flow of a commit's checks asked again by their pages' validators, as {@link checksRelisted}
 * makes it: that nothing changed, or every check, or nothing where the forge has no such
 * repository or commit, or shows none to the token.
 *
 * On GitHub the check runs are asked first, each page by its validators as `Listing.relisted` asks
 * one. Where they changed, the statuses are read whole; where they did not, the statuses are asked
 * by their own validators, and where those changed, the check runs are read whole after them, as
 * every check is then needed. Elsewhere the statuses alone are asked.
 */
export class Rechecking implements Flow<Rechecked | undefined> {
    readonly #runs: Listing<Check> | undefined;
    readonly #statuses: Listing<Check>;
    readonly #validators: CheckValidators;
    /** Whether each listing ended with the last page its validators name. */
    #ended = false;
    // Where the run stands, which `start` sets as every run begins.
    #relisting!: Relisting<Check>;
    #asking!: Asking;
    #ran: Relisted<Check> | undefined;
    #listed: Relisted<Check> | undefined;

    /** @internal */
    constructor(
        runs: Listing<Check> | undefined,
        statuses: Listing<Check>,
        validators: CheckValidators,
    ) {
        this.#runs = runs;
        this.#statuses = statuses;
        this.#validators = validators;
    }

    /**
     * This rechecking, told that both listings ended with the last page their validators name, as
     * they did where the checks listed with them were `whole`: no page past those is asked where
     * none of them changed, as `Relisting.ended` says.
     */
    ended(): this {
        this.#ended = true;
        return this;
    }

    start(): HttpRequest {
        this.#ran = undefined;
        this.#listed = undefined;
        return this.#ask(this.#runs === undefined ? 'statuses' : 'runs');
    }

    /**
     * @throws {ForgeError} as each listing asked again is refused: where the forge refuses a page,
     *   answers one that is too long or not a listing, or answers that a page asked whatever it
     *   holds did not change
     */
    answer(response: HttpResponse): Step<Rechecked | undefined> {
        const step = this.#relisting.answer(response);
        if (step.act === 'send') {
            return step;
        }
        // Where the forge lists no check runs, the statuses alone are asked, by their validators.
        const first = this.#asking === 'runs' || this.#runs === undefined;
        if (step.found === undefined) {
            // The first listing says whether there is such a commit; one after it that answers
            // there is none lists nothing.
            if (first) {
                return { act: 'done', found: undefined };
            }
            return this.#past(NOTHING);
        }
        return this.#past(step.found);
    }

    run(send: Send): Promise<Rechecked | undefined> {
        return run(this, send);
    }

    /** The first request of what `asking` asks. */
    #ask(asking: Asking): HttpRequest {
        this.#asking = asking;
        const runs = this.#runs;
        if (runs !== undefined && (asking === 'runs' || asking === 'runsWhole')) {
            this.#relisting = runs.relisted(asking === 'runs' ? this.#validators.runs() : []);
        } else {
            const known = asking === 'statuses' ? this.#validators.statuses() : [];
            this.#relisting = this.#statuses.relisted(known);
        }
        if (this.#ended) {
            this.#relisting.ended();
        }
        return this.#relisting.start();
    }

    /** What is asked after the listing asked came to `found`. */
    #past(found: Relisted<Check>): Step<Rechecked | undefined> {
        const unchanged = found === 'unchanged';
        switch (this.#asking) {
            case 'runs':
                this.#ran = found;
                return {
                    act: 'send',
                    request: this.#ask(unchanged ? 'statuses' : 'statusesWhole'),
                };
            case 'runsWhole':
                this.#ran = found;
                return this.#done();
            default:
                // The statuses read whole are never unchanged, as they are asked by no validators.
                if (unchanged) {
                    return { act: 'done', found: 'unchanged' };
                }
                this.#listed = found;
                if (this.#asking === 'statuses' && this.#runs !== undefined) {
                    return { act: 'send', request: this.#ask('runsWhole') };
                }
                return this.#done();
        }
    }

    /** Every check read, the check runs first. */
    #done(): Step<Rechecked | undefined> {
        const checks: Check[] = [];
        let whole = true;
        const pages: (readonly Validators[])[] = [];
        for (const found of [this.#ran, this.#listed]) {
            if (found === undefined || found === 'unchanged') {
                pages.push([]);
                continue;
            }
            // One at a time: a listing holds as many as a caller's limit lets it.
            for (const check of found.listed.items()) {
                checks.push(check);
            }
            whole &&= found.listed.whole();
            pages.push(found.validators);
        }
        const [runs, statuses] = pages;
        return {
            act: 'done',
            found: {
                listed: new Listed(checks, whole),
                validators: new CheckValidators(runs, statuses),
            },
        };
    }
}

/**
 * The checks `checking` reads, asked again by `validators`, those each page of their listings was
 * answered with when they were last read, as a {@link Rechecked} listing hands them back: a poll of
 * a commit's checks, which reads them again only where a page changed. Given none, they are read
 * whole, as `checking` reads them.
 */
export function checksRelisted(checking: Checking, validators: CheckValidators): Rechecking {
    const [runs, statuses] = checking.listings();
    return new Rechecking(runs, statuses, validators);
}
