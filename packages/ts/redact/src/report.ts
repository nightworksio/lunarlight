import { byBytes } from '@nightworksio/lunarlight-shared';

/**
 * Which rule fired, and how often.
 *
 * An audit log wants to know that a credential was about to be written, and by which rule it was
 * recognised, and it must not learn the credential to say so. So a report holds names and counts
 * and has nowhere to put a value. Hand over a new `Map`, and read it after. A rule is named by its
 * kind and its own name:
 *
 * - `key:client_secret`, the entry of the {@link Keys} that matched;
 * - `shape:jwt`, the {@link Shape} that matched;
 * - `known:SMTP_PASSWORD`, the name of the known value, or `known` where it has none;
 * - `overlong`, a line a {@link Stream} could not read whole.
 *
 * Each marker written is counted once. Where several rules matched the same text it counts for the
 * one whose match starts first, and then for a known value before a shape, and an earlier rule
 * before a later one.
 *
 * A report that was added to lists its rules in the order of their names, by their bytes of UTF-8,
 * whichever fired first: the order the Rust crate's report has.
 */
export type Report = Map<string, number>;

/** Counts one marker written for `rule`. */
export function count(report: Report, rule: string): void {
    report.set(rule, (report.get(rule) ?? 0) + 1);
}

/**
 * Puts the rules of `report` in the order of their names, by their bytes of UTF-8, which is the
 * order of their code points.
 */
export function inOrder(report: Report): void {
    const rules = Array.from(report).sort(([one], [other]) => byBytes(one, other));
    report.clear();
    for (const [rule, times] of rules) {
        report.set(rule, times);
    }
}
