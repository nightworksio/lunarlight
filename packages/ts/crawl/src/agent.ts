// The rules of a robots.txt that apply to one crawler, and what they say of a path.

import { largest } from '@nightworksio/lunarlight-shared';

import { type Group, isStar, names } from './group.ts';
import { encoded, matches, type Steps } from './path.ts';
import type { Robots, Rule } from './robots.ts';

/** The path of the robots.txt itself, as it is matched: RFC 9309 always allows it. */
const ROBOTS_TXT = '/robots.txt';

/**
 * Which groups of a robots.txt apply to a crawler. `named` is RFC 9309's section 2.2.1: the groups
 * that name the crawler, merged into one, or, where none does, the groups of `*`; a group of its
 * own is all a crawler is told, so a site that gives a crawler a few rules of its own lets it go
 * wherever they do not say. `merged` takes the groups that name the crawler and the groups of `*`
 * together, as some crawlers read a file: a site that gives a crawler a few `Allow` rules of its
 * own and closes the rest with `User-agent: *` and `Disallow: /` is read as closed but for those.
 */
export type Grouping = 'named' | 'merged';

/**
 * Why a robots.txt allows a path or does not, the same word in every language: `matched`, a rule
 * matched, the most specific of those that did, the one with the most bytes and an `Allow` before a
 * `Disallow` of as many; `unmatched`, no rule matched, so the path is allowed; `robots_txt`, the
 * path is `/robots.txt`, which RFC 9309 always allows; `unavailable`, there is no robots.txt, so
 * the path is allowed; `unreachable`, the robots.txt could not be reached, so the path is
 * disallowed; `too_long`, the path is longer than `Limits.mostPathBytes`, so it is disallowed
 * rather than matched in part; `spent`, the rules took every step of `Limits.mostSteps` before they
 * were all matched, so the path is disallowed, as a rule not matched to its end might have been the
 * one that disallows it.
 */
export type By =
    'matched' | 'unmatched' | 'robots_txt' | 'unavailable' | 'unreachable' | 'too_long' | 'spent';

/** What a robots.txt says of a path, and why. */
export interface Verdict {
    /** Whether the path may be fetched. */
    readonly allowed: boolean;
    /** Why. */
    readonly by: By;
    /** The rule that decided, where one did. */
    readonly rule: Rule | undefined;
}

/** A verdict no rule decided. */
function verdict(by: Exclude<By, 'matched'>): Verdict {
    const allowed = by === 'unmatched' || by === 'robots_txt' || by === 'unavailable';
    return { allowed, by, rule: undefined };
}

/**
 * Whether `rule` decides over `best`, the rule that decided so far, as RFC 9309 has the most
 * specific match decide: the one with the most bytes, and an `Allow` over a `Disallow` of as many.
 */
function outranks(rule: Rule, best: Rule | undefined): boolean {
    if (best === undefined) {
        return true;
    }
    const [length, bestLength] = [rule.matched.length, best.matched.length];
    return length > bestLength || (length === bestLength && rule.allows && !best.allows);
}

/**
 * The rules of a robots.txt that apply to one crawler, from `Robots.agent`: those of the groups
 * that apply to it, in the order the file writes them.
 */
export class Agent {
    /** Whether a group names the crawler, rather than the crawler being told only what `*` is. */
    readonly named: boolean;
    /**
     * How long to wait between two requests, in milliseconds: the largest crawl delay of the groups
     * that apply, where one says any.
     */
    readonly crawlDelay: number | undefined;
    readonly #robots: Robots;
    readonly #groups: readonly Group[];

    /** @internal */
    constructor(robots: Robots, token: string, grouping: Grouping) {
        this.#robots = robots;
        this.named = robots.groups.some((group) => names(group, token));
        const named = this.named;
        this.#groups = robots.groups.filter((group) => {
            if (grouping === 'merged') {
                return names(group, token) || isStar(group);
            }
            return named ? names(group, token) : isStar(group);
        });
        const delays = this.#groups.flatMap((group) =>
            group.delay === undefined ? [] : [group.delay],
        );
        this.crawlDelay = delays.length === 0 ? undefined : largest(delays);
    }

    /**
     * What the rules say of `path`, the path of an address and its query, as the request asks for
     * it: `/shop/cart?id=1`. An empty path is `/`.
     *
     * The path is percent-encoded as RFC 9309 compares it, and held to `Limits.mostPathBytes`. Each
     * rule is matched with one place to go back to, so it costs at most its length times the
     * path's, and every rule together at most `Limits.mostSteps`.
     */
    check(path: string): Verdict {
        const robots = this.#robots;
        if (robots.availability !== 'read') {
            return verdict(robots.availability);
        }
        const limits = robots.limits;
        // The encoding stops just past the longer of the bound and `/robots.txt`: one it stops is
        // longer than both, so it is neither the robots.txt nor a path that is answered, and the
        // rest of a long path is never encoded.
        const most = Math.max(limits.mostPathBytes(), ROBOTS_TXT.length);
        const asked = encoded(path === '' ? '/' : path, true, most);
        if (asked === ROBOTS_TXT) {
            return verdict('robots_txt');
        }
        if (asked.length > limits.mostPathBytes()) {
            return verdict('too_long');
        }
        const steps: Steps = { left: limits.mostSteps() };
        let best: Rule | undefined;
        for (const group of this.#groups) {
            for (const rule of robots.rules.slice(group.from, group.to)) {
                const matched = matches(rule.matched, asked, steps);
                if (matched === undefined) {
                    return verdict('spent');
                }
                if (matched && outranks(rule, best)) {
                    best = rule;
                }
            }
        }
        return best === undefined
            ? verdict('unmatched')
            : { allowed: best.allows, by: 'matched', rule: best };
    }

    /** Whether the crawler may fetch `path`: whether `check` says it is allowed. */
    allows(path: string): boolean {
        return this.check(path).allowed;
    }
}
