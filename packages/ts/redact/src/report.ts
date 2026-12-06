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
    const rules = Array.from(report).sort(([one], [other]) => byPoints(one, other));
    report.clear();
    for (const [rule, times] of rules) {
        report.set(rule, times);
    }
}

/**
 * Which of two names that differ comes first by code points. Not by the units of UTF-16, which is how
 * strings compare: there a character past U+FFFF comes before one from U+E000 on.
 */
function byPoints(one: string, other: string): number {
    const [points, others] = [Array.from(one), Array.from(other)];
    const at = points.findIndex((point, index) => point !== others[index]);
    // Nothing of `one` differs, and no two rules have one name: it is the start of `other`.
    if (at < 0) {
        return -1;
    }
    return Number(points[at]?.codePointAt(0)) - (others[at]?.codePointAt(0) ?? -1);
}
