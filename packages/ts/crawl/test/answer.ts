// What this package answers for a vector of `vectors/crawl/`, whose shapes are written at the head
// of `crates/lunarlight-crawl/tests/vectors.rs`. The kind of a case is its directory, `robots`,
// `sitemap/read` or `sitemap/write`, which `cases.ts` hands over as `kind`, and a case of any other
// is refused rather than answered as one it resembles.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import { Entry, Limits, Robots, Sitemap, SitemapError } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'robots':
            return robots(rest);
        case 'sitemap/read':
            return read(rest);
        case 'sitemap/write':
            return write(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/**
 * The line a refused sitemap names beside its kind, for every kind but `xml`, whose byte each reader
 * says for itself.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof SitemapError && error.kind !== 'xml' ? { line: error.line } : {};
}

/** The limits a vector sets, each the default where it is left out. */
function limitsOf(value: unknown): Limits {
    const set = fields(value ?? {}, [
        'bytes',
        'rules',
        'rule_bytes',
        'wildcards',
        'path_bytes',
        'steps',
        'sitemap_bytes',
        'entries',
    ]);
    const bound = (name: string, otherwise: number): number => {
        const given = set[name];
        if (given !== undefined && typeof given !== 'number') {
            throw new TypeError(`${JSON.stringify(given)} is no number`);
        }
        return given ?? otherwise;
    };
    const defaults = new Limits();
    return defaults
        .bytes(bound('bytes', defaults.mostBytes()))
        .rules(bound('rules', defaults.mostRules()))
        .ruleBytes(bound('rule_bytes', defaults.mostRuleBytes()))
        .wildcards(bound('wildcards', defaults.mostWildcards()))
        .pathBytes(bound('path_bytes', defaults.mostPathBytes()))
        .steps(bound('steps', defaults.mostSteps()))
        .sitemapBytes(bound('sitemap_bytes', defaults.mostSitemapBytes()))
        .entries(bound('entries', defaults.mostEntries()));
}

/** What a robots.txt answered with a status says of each path asked, for one crawler. */
function robots(rest: Fields): unknown {
    const input = fields(rest, ['text', 'status', 'agent', 'grouping', 'limits', 'paths']);
    const limits = limitsOf(input['limits']);
    const status = input['status'] === undefined ? 200 : input['status'];
    const file =
        status === null
            ? Robots.unreachable()
            : Robots.answered(number(status), text(input['text']), limits);
    const grouping = optional(input['grouping']) ?? 'named';
    if (grouping !== 'named' && grouping !== 'merged') {
        throw new TypeError(`no grouping is called ${grouping}`);
    }
    const agent = file.agent(text(input['agent']), grouping);
    const verdicts = list(input['paths']).map((asked) => {
        const path = text(asked);
        const { allowed, by, rule } = agent.check(path);
        return {
            path,
            allowed,
            by,
            rule:
                rule === undefined
                    ? null
                    : { allow: rule.allows, pattern: rule.pattern, line: rule.line },
        };
    });
    return {
        availability: file.availability,
        cut: file.cut,
        skipped: file.skipped,
        sitemaps: file.sitemaps,
        named: agent.named,
        crawl_delay_ms: agent.crawlDelay ?? null,
        verdicts,
    };
}

/** An entry as a vector writes it. */
function entryOf(entry: Entry): Fields {
    return {
        loc: entry.loc,
        lastmod: entry.lastmod ?? null,
        changefreq: entry.changefreq ?? null,
        priority: entry.priority ?? null,
        images: entry.images,
    };
}

/** The sitemap of a vector's bytes, read within its limits. */
function read(rest: Fields): unknown {
    const input = fields(rest, ['text', 'base64', 'limits', 'url']);
    const [written, base64] = [optional(input['text']), optional(input['base64'])];
    if ((written === undefined) === (base64 === undefined)) {
        throw new TypeError('a sitemap is a text or base64, one of them');
    }
    const bytes = written === undefined ? fromBase64(base64 ?? '') : utf8(written);
    if (bytes === undefined) {
        throw new TypeError(`${String(base64)} is no base64`);
    }
    const sitemap = Sitemap.read(bytes, limitsOf(input['limits']));
    const url = optional(input['url']);
    return {
        index: sitemap.isIndex,
        skipped: sitemap.skipped,
        entries: sitemap.entries.map((entry) =>
            url === undefined
                ? entryOf(entry)
                : { ...entryOf(entry), within: sitemap.within(url, entry) },
        ),
    };
}

/** The text of the sitemap or index a vector's entries make. */
function write(rest: Fields): string {
    const input = fields(rest, ['index', 'entries']);
    const entries = list(input['entries']).map((value) => {
        const entry = fields(value, ['loc', 'lastmod', 'changefreq', 'priority', 'images']);
        return new Entry(
            text(entry['loc']),
            optional(entry['lastmod']),
            optional(entry['changefreq']),
            optional(entry['priority']),
            list(entry['images']).map(text),
        );
    });
    return input['index'] === true ? Sitemap.index(entries).write() : Sitemap.urls(entries).write();
}
