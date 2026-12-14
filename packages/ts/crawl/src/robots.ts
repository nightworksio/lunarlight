// A robots.txt, read as RFC 9309 reads it, within bounds.

import { lossy, lower, trimmed, utf8 } from '@nightworksio/lunarlight-bytes';

import { Agent, type Grouping } from './agent.ts';
import { type Group, type Name, token } from './group.ts';
import { Limits } from './limits.ts';
import { encoded } from './path.ts';

/**
 * The most a crawl delay says, in seconds: what a site writes past it, it means as never, and a
 * count of milliseconds stays exact in every language's numbers.
 */
export const MOST_CRAWL_DELAY_SECONDS = 1_000_000_000;

/**
 * Whether a robots.txt was read, and if not, what its answer means, as RFC 9309's section 2.3.1
 * reads the status of the answer to `/robots.txt`: `read`, a success whose text says what it says;
 * `unavailable`, a 4xx other than 429 or a redirect the caller did not follow to its end, so there
 * is no robots.txt and every path is allowed; `unreachable`, a 5xx, a 429 or no answer, so the site
 * cannot say what it allows and every path is disallowed.
 */
export type Availability = 'read' | 'unavailable' | 'unreachable';

/** A rule of a group: a path it allows or disallows. */
export class Rule {
    /** Whether it is an `Allow`, rather than a `Disallow`. */
    readonly allows: boolean;
    /** Its pattern as the file writes it, its white space trimmed. */
    readonly pattern: string;
    /** The line it is on, counted from 1. */
    readonly line: number;
    /** The pattern as it is matched, percent-encoded as a path is. */
    readonly matched: string;

    /**
     * A rule whose pattern is encoded no further than just past `most` bytes, the bound a longer
     * one is skipped for.
     *
     * @internal
     */
    constructor(allows: boolean, pattern: string, line: number, most: number) {
        this.allows = allows;
        this.pattern = pattern;
        this.line = line;
        this.matched = encoded(pattern, false, most);
    }
}

/** What RFC 9309 counts as white space around a record's key and value. */
const SPACE = ' \t';

/**
 * A robots.txt, read: its groups and their rules, the sitemaps it names, and whether it was read at
 * all.
 *
 * A file is read line by line. A record is a key, a `:` and a value, with a `#` and what follows it
 * a comment, and a line that is no record is passed over. A run of `User-agent` lines starts a
 * group, which takes the `Allow`, `Disallow` and `Crawl-delay` lines that follow; a `User-agent`
 * line after one of those starts the next group. Blank lines, `Sitemap` lines and records of any
 * other key end nothing, as RFC 9309 has a record it does not define leave the groups as they are.
 * A rule before every `User-agent` line is in no group, and is not read.
 *
 * `Crawl-delay` is no part of RFC 9309, and sites write it for the crawlers that read it: a number
 * of seconds, with a fraction or without, read to the millisecond. A group with several holds the
 * largest.
 */
export class Robots {
    /** Whether it was read, and if not, what its answer means. */
    readonly availability: Availability;
    /** The addresses of the sitemaps it names, as it writes them, in order. */
    readonly sitemaps: readonly string[];
    /**
     * Whether the text went on past `Limits.mostBytes`, so that what follows the last line end
     * within them was not read.
     */
    readonly cut: boolean;
    /**
     * How many rules were not read for their length, their wildcards or the number of rules before
     * them. A caller that would rather not guess what they said stays away from a site that has
     * some.
     */
    readonly skipped: number;
    /** @internal */
    readonly groups: readonly Group[];
    /** @internal */
    readonly rules: readonly Rule[];
    /** @internal */
    readonly limits: Limits;

    private constructor(
        availability: Availability,
        limits: Limits,
        read: {
            readonly groups: readonly Group[];
            readonly rules: readonly Rule[];
            readonly sitemaps: readonly string[];
            readonly cut: boolean;
            readonly skipped: number;
        } = { groups: [], rules: [], sitemaps: [], cut: false, skipped: 0 },
    ) {
        this.availability = availability;
        this.limits = limits;
        this.groups = read.groups;
        this.rules = read.rules;
        this.sitemaps = read.sitemaps;
        this.cut = read.cut;
        this.skipped = read.skipped;
    }

    /**
     * The robots.txt `text`, read within `limits`.
     *
     * A byte order mark at its start is passed over. The text is read up to the last line end
     * within its first `Limits.mostBytes`, and `cut` says when it went on past them: a line cut in
     * two could say less than it was written to say, as a `Disallow: /admin` cut to `Disallow: /`
     * says more.
     */
    static read(text: string, limits: Limits = new Limits()): Robots {
        const body = text.startsWith('\ufeff') ? text.slice(1) : text;
        const [within, cut] = withinBytes(body, limits.mostBytes());
        const reading = new Reading(limits);
        for (const [index, line] of lines(within).entries()) {
            reading.line(line, index + 1);
        }
        return new Robots('read', limits, { ...reading.read(), cut });
    }

    /**
     * What the answer to `/robots.txt` says, by its `status` and its `text`, as RFC 9309's
     * section 2.3.1 reads it: a 2xx is read, a 3xx the caller did not follow to its end and a 4xx
     * other than 429 are `unavailable`, and a 429, a 5xx and any other status `unreachable`.
     */
    static answered(status: number, text: string, limits: Limits = new Limits()): Robots {
        if (status >= 200 && status <= 299) {
            return Robots.read(text, limits);
        }
        if (status >= 300 && status <= 499 && status !== 429) {
            return new Robots('unavailable', limits);
        }
        return new Robots('unreachable', limits);
    }

    /**
     * A robots.txt that got no answer at all, a refused connection or a time out: `unreachable`, so
     * every path is disallowed.
     */
    static unreachable(): Robots {
        return new Robots('unreachable', new Limits());
    }

    /** A robots.txt there is none of: `unavailable`, so every path is allowed. */
    static unavailable(): Robots {
        return new Robots('unavailable', new Limits());
    }

    /**
     * The rules that apply to the crawler whose product token `agent` starts with, gathered as
     * `grouping` says.
     */
    agent(agent: string, grouping: Grouping = 'named'): Agent {
        return new Agent(this, token(agent), grouping);
    }

    /**
     * Whether the crawler `agent` may fetch `path`, the groups gathered as RFC 9309 gathers them:
     * `Agent.allows` of `agent` with the `named` grouping.
     */
    allows(agent: string, path: string): boolean {
        return this.agent(agent, 'named').allows(path);
    }
}

/**
 * The longest start of `text` of at most `most` bytes of UTF-8 that ends at a line end, and whether
 * that is less than all of it.
 */
export function withinBytes(text: string, most: number): [string, boolean] {
    const bytes = utf8(text);
    if (bytes.length <= most) {
        return [text, false];
    }
    let end = 0;
    for (let at = most - 1; at >= 0; at--) {
        if (bytes[at] === 0x0a || bytes[at] === 0x0d) {
            end = at + 1;
            break;
        }
    }
    return [lossy(bytes.subarray(0, end)), true];
}

/**
 * The lines of `text`, each without its end: `\r\n`, `\r` or `\n`, as RFC 9309 ends a line. A text
 * that ends with a line end has no empty line after it.
 */
export function lines(text: string): string[] {
    if (text === '') {
        return [];
    }
    const split = text.split(/\r\n|\r|\n/);
    if (/[\r\n]$/.test(text)) {
        split.pop();
    }
    return split;
}

/**
 * The milliseconds a `Crawl-delay` of `value` says: digits, and digits after a `.` if it has a
 * fraction, which is read to the millisecond. Anything else is no delay.
 */
export function delay(value: string): number | undefined {
    if (!/^\d+(?:\.\d+)?$/.test(value)) {
        return undefined;
    }
    const point = value.indexOf('.');
    const whole = point < 0 ? value : value.slice(0, point);
    let seconds = 0;
    for (const figure of whole) {
        seconds = Math.min(seconds * 10 + Number(figure), MOST_CRAWL_DELAY_SECONDS);
    }
    const millis =
        point >= 0 && seconds < MOST_CRAWL_DELAY_SECONDS
            ? Number(
                  value
                      .slice(point + 1)
                      .padEnd(3, '0')
                      .slice(0, 3),
              )
            : 0;
    return seconds * 1000 + millis;
}

/** A file being read. */
class Reading {
    readonly #limits: Limits;
    readonly #groups: Group[] = [];
    readonly #rules: Rule[] = [];
    readonly #sitemaps: string[] = [];
    #skipped = 0;
    /**
     * The group whose last record was a `User-agent` line, where the last record was one, so that
     * the next one names a crawler of the same group.
     */
    #naming: Group | undefined;

    constructor(limits: Limits) {
        this.#limits = limits;
    }

    /** What was read. */
    read(): {
        groups: readonly Group[];
        rules: readonly Rule[];
        sitemaps: readonly string[];
        skipped: number;
    } {
        return {
            groups: this.#groups,
            rules: this.#rules,
            sitemaps: this.#sitemaps,
            skipped: this.#skipped,
        };
    }

    /** Reads the line `line`, which is the `number`th. */
    line(line: string, number: number): void {
        const hash = line.indexOf('#');
        const record = hash < 0 ? line : line.slice(0, hash);
        const colon = record.indexOf(':');
        if (colon < 0) {
            return;
        }
        const key = lower(trimmed(record.slice(0, colon), SPACE));
        const value = trimmed(record.slice(colon + 1), SPACE);
        switch (key) {
            case 'user-agent':
                this.#userAgent(value);
                break;
            case 'allow':
                this.#rule(true, value, number);
                break;
            case 'disallow':
                this.#rule(false, value, number);
                break;
            case 'crawl-delay':
                this.#crawlDelay(value);
                break;
            case 'sitemap':
                if (value !== '') {
                    this.#sitemaps.push(value);
                }
                break;
            default:
                break;
        }
    }

    #userAgent(value: string): void {
        if (this.#naming === undefined) {
            const at = this.#rules.length;
            this.#naming = { names: [], from: at, to: at, delay: undefined };
            this.#groups.push(this.#naming);
        }
        const name: Name = value.startsWith('*') ? { star: true } : { product: token(value) };
        this.#naming.names.push(name);
    }

    #rule(allows: boolean, value: string, line: number): void {
        const group = this.#groups.at(-1);
        if (group === undefined) {
            return;
        }
        this.#naming = undefined;
        // An empty pattern matches nothing: RFC 9309's empty `Disallow` allows what it would have
        // disallowed.
        if (value === '') {
            return;
        }
        const limits = this.#limits;
        // A pattern longer than the bound is skipped, so its encoding stops just past it.
        const rule = new Rule(allows, value, line, limits.mostRuleBytes());
        const wildcards = rule.matched.split('*').length - 1;
        if (
            this.#rules.length >= limits.mostRules() ||
            rule.matched.length > limits.mostRuleBytes() ||
            wildcards > limits.mostWildcards()
        ) {
            this.#skipped++;
            return;
        }
        this.#rules.push(rule);
        group.to = this.#rules.length;
    }

    #crawlDelay(value: string): void {
        const group = this.#groups.at(-1);
        if (group === undefined) {
            return;
        }
        this.#naming = undefined;
        const said = delay(value);
        if (said !== undefined) {
            group.delay = group.delay === undefined ? said : Math.max(group.delay, said);
        }
    }
}
