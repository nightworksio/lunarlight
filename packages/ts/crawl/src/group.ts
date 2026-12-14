// The groups of a robots.txt, and whom each names.

import { lower } from '@nightworksio/lunarlight-bytes';

/** Whom a `User-agent` line names: `*`, every crawler no group names, or a product token. */
export type Name = { readonly star: true } | { readonly product: string };

/** A group: the crawlers its `User-agent` lines name, the rules that follow them, and its delay. */
export interface Group {
    readonly names: Name[];
    /** Where its rules start among the file's: a group's rules follow each other. */
    readonly from: number;
    /** Where they end. */
    to: number;
    /** In milliseconds. */
    delay: number | undefined;
}

/**
 * The product token `agent` starts with, in lower case: its run of the letters, `_` and `-` RFC
 * 9309 makes a token of, so that `ExampleBot`, `examplebot/1.0` and
 * `ExampleBot (+https://example.com/bot)` are one.
 */
export function token(agent: string): string {
    let end = 0;
    while (/^[A-Za-z_-]$/.test(agent.charAt(end))) {
        end++;
    }
    return lower(agent.slice(0, end));
}

/** Whether `group` names the crawler of the product token `named`, an empty one naming none. */
export function names(group: Group, named: string): boolean {
    return named !== '' && group.names.some((name) => 'product' in name && name.product === named);
}

/** Whether `group` is one of `*`. */
export function isStar(group: Group): boolean {
    return group.names.some((name) => 'star' in name);
}
