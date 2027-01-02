/**
 * A site's robots.txt and its sitemaps, read as a polite crawler reads them, within bounds, and
 * sitemaps written, as the Rust crate `lunarlight-crawl` reads and writes them, answering its
 * vectors.
 *
 * `Robots.answered` reads the answer to `/robots.txt` by its status, as RFC 9309 says: a success is
 * read, a 4xx is no file, so every path is allowed, and a 5xx, a 429 or no answer at all says the
 * site cannot say, so nothing is. `Robots.agent` gathers the rules that apply to a crawler by its
 * product token, as RFC 9309 does or, with the `merged` grouping, the named groups and those of `*`
 * together, and `Agent.check` says what they say of a path: the rule with the most bytes decides,
 * and an `Allow` wins a tie. Each rule is matched with one place to go back to, within the steps
 * `Limits` allows a question, so a file written to make a crawler spend its time costs it no more.
 *
 * `Sitemap.read` reads a sitemap or a sitemap index an element at a time, so no document type and no
 * entity it declares is ever read, and `Sitemap.write` writes one with each address once and every
 * text escaped. Nothing is fetched: the caller fetches each file and hands over what it answered.
 */

export { Agent, type By, type Grouping, type Verdict } from './agent.ts';
export {
    KINDS,
    type Kind,
    SitemapError,
    WRITE_KINDS,
    WriteError,
    type WriteKind,
    says,
} from './error.ts';
export {
    BYTES,
    ENTRIES,
    Limits,
    PATH_BYTES,
    RULE_BYTES,
    RULES,
    SITEMAP_BYTES,
    STEPS,
    WILDCARDS,
} from './limits.ts';
export { type Availability, MOST_CRAWL_DELAY_SECONDS, Robots, Rule } from './robots.ts';
export {
    Entry,
    IMAGE_NAMESPACE,
    MOST_DEPTH,
    MOST_ENTRIES,
    MOST_IMAGES,
    MOST_SITEMAP_BYTES,
    NAMESPACE,
    Sitemap,
} from './sitemap.ts';
