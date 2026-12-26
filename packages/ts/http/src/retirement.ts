// What an answer says of a route that is going, written as the Rust crate's `Retirement` writes it:
// since when it is deprecated (`Deprecation`, RFC 9745), when it goes (`Sunset`, RFC 8594), and by a
// `Link` what follows it and where the change is explained.

import { writeHttpDate } from './date.ts';
import { timestamp } from './timestamp.ts';

/** Why a route's retirement cannot be said, by its name in every language. */
export type RetirementFault = 'moment' | 'order' | 'target';

const SAYS: Readonly<Record<RetirementFault, string>> = {
    moment: 'a moment of a retirement is no RFC 3339 timestamp from 1970 on',
    order: 'the route goes before it is deprecated',
    target: "a link's target is empty or holds a character no target does",
};

/** Why a route's retirement cannot be said. */
export class RetirementError extends Error {
    override readonly name = 'RetirementError';
    readonly kind: RetirementFault;

    /** @internal */
    constructor(kind: RetirementFault) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** A route's retirement: each moment in whole seconds since 1970, and each link's target. */
interface Said {
    readonly since: number;
    readonly sunset?: number;
    readonly successor?: string;
    readonly documentation?: string;
}

/** A route that is going. Each change answers a new one. */
export class Retirement {
    readonly #said: Said;

    private constructor(said: Said) {
        this.#said = said;
    }

    /**
     * Deprecated since `since`, which may be to come, and gone at `sunset` where that is decided,
     * each an RFC 3339 timestamp and kept to its second. It throws a {@link RetirementError}: of
     * `moment` where one is no timestamp or before 1970, and of `order` where the route goes before
     * it is deprecated, which RFC 9745, section 4, forbids.
     */
    static read(since: string, sunset?: string): Retirement {
        const from = moment(since);
        if (sunset === undefined) {
            return new Retirement({ since: from });
        }
        const to = moment(sunset);
        if (to < from) {
            throw new RetirementError('order');
        }
        return new Retirement({ since: from, sunset: to });
    }

    /**
     * The same, followed by what is at `target`, a URL or a path (`successor-version`, RFC 5829). It
     * throws a {@link RetirementError} of `target` where that is empty or holds a character no
     * link's target does.
     */
    followedBy(target: string): Retirement {
        return new Retirement({ ...this.#said, successor: linked(target) });
    }

    /** The same, explained to a person at `target` (`deprecation`, RFC 9745, section 3). */
    explainedAt(target: string): Retirement {
        return new Retirement({ ...this.#said, documentation: linked(target) });
    }

    /** Each header's name in lower case and its value, in one order. */
    write(): readonly (readonly [string, string])[] {
        const { since, sunset, successor, documentation } = this.#said;
        const headers: (readonly [string, string])[] = [['deprecation', `@${since}`]];
        const date = sunset === undefined ? undefined : writeHttpDate(sunset);
        if (date !== undefined) {
            headers.push(['sunset', date]);
        }
        const links = [
            ...link(successor, 'successor-version'),
            ...link(documentation, 'deprecation'),
        ];
        if (links.length > 0) {
            headers.push(['link', links.join(', ')]);
        }
        return headers;
    }
}

/** The second `text` names. */
function moment(text: string): number {
    const at = timestamp(text);
    if (at === undefined || at < 0n) {
        throw new RetirementError('moment');
    }
    return Number(at / 1_000_000_000n);
}

/** `target`, where a `Link` can hold it as it is: visible ASCII, and nothing that ends it. */
function linked(target: string): string {
    if (!/^[\x21\x23-\x3b\x3d\x3f-\x7e]+$/.test(target)) {
        throw new RetirementError('target');
    }
    return target;
}

/** The link to `target`, where there is one. */
function link(target: string | undefined, relation: string): readonly string[] {
    return target === undefined ? [] : [`<${target}>; rel="${relation}"`];
}
