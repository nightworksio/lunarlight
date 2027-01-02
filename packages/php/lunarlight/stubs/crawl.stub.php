<?php

// The classes ext-lunarlight registers for `crawl`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Crawl\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crawl {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use TypeError;
    use ValueError;

    /**
     * Whether a robots.txt was read, and if not, what its answer means, as RFC 9309's section 2.3.1
     * reads the status of the answer to `/robots.txt`.
     */
    enum Availability: string
    {
        /** The answer was a success, and its text was read. */
        case Read = 'read';

        /**
         * The answer was a 4xx other than 429, or a redirect the caller did not follow to its end:
         * there is no robots.txt, and every path is allowed.
         */
        case Unavailable = 'unavailable';

        /**
         * The answer was a 5xx, a 429, or none at all: the site cannot say what it allows, and every
         * path is disallowed.
         */
        case Unreachable = 'unreachable';
    }

    /** Which groups of a robots.txt apply to a crawler. */
    enum Grouping: string
    {
        /**
         * As RFC 9309's section 2.2.1 has it: the groups that name the crawler, merged into one, or,
         * where none does, the groups of `*`.
         */
        case Named = 'named';

        /**
         * The groups that name the crawler and the groups of `*` together, as some crawlers read a
         * file: a site that gives a crawler a few `Allow` rules of its own and closes the rest with
         * `User-agent: *` and `Disallow: /` is read as closed but for those.
         */
        case Merged = 'merged';
    }

    /** Why a {@see Verdict} says what it says. */
    enum By: string
    {
        /** A rule matched, the most specific of those that did, and decides. */
        case Matched = 'matched';

        /** No rule matched, so the path is allowed. */
        case Unmatched = 'unmatched';

        /** The path is `/robots.txt`, which is always allowed. */
        case RobotsTxt = 'robots_txt';

        /** There is no robots.txt, so the path is allowed. */
        case Unavailable = 'unavailable';

        /** The robots.txt could not be fetched, so the path is disallowed. */
        case Unreachable = 'unreachable';

        /** The path is longer than {@see Limits::mostPathBytes()}, so it is disallowed. */
        case TooLong = 'too_long';

        /** The rules took every step of {@see Limits::mostSteps()}, so the path is disallowed. */
        case Spent = 'spent';
    }

    /** Why a sitemap was refused. */
    enum Reason: string
    {
        /** The bytes are more than the limits read, and none of them was read. */
        case TooLarge = 'too_large';

        /** The bytes are not UTF-8, which the sitemap protocol asks a sitemap to be written in. */
        case Encoding = 'encoding';

        /** The text is not XML that is read: a document type, an unknown entity, an element left open. */
        case Xml = 'xml';

        /** Elements nest deeper than a sitemap's do. */
        case TooDeep = 'too_deep';

        /** The root element is neither a `urlset` nor a `sitemapindex`. */
        case NotASitemap = 'not_a_sitemap';

        /** The sitemap holds more entries than the limits read. */
        case TooMany = 'too_many';
    }

    /** Why a sitemap was not written. */
    enum WriteReason: string
    {
        /**
         * A text of an entry holds a character no spelling makes XML: a control character other than
         * a tab, a line feed or a carriage return, or `U+FFFE` or `U+FFFF`.
         */
        case Unwritable = 'unwritable';

        /** There are more entries than the protocol lets one sitemap hold, each address once. */
        case TooMany = 'too_many';

        /** The sitemap would be larger than the protocol lets one be. */
        case TooLarge = 'too_large';
    }

    /**
     * Why a sitemap was refused, and where: the reason, the byte and its line, and the limit it
     * passed. It holds nothing of the sitemap. Only the extension makes one. Where the extension
     * carries `problem`, it explains itself as the problem its reader sees.
     */
    final class SitemapError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** Where it is, in bytes from the start of the sitemap. */
        public readonly int $at;

        /** The line of the sitemap {@see SitemapError::$at} is on, counted from 1. */
        public readonly int $sitemapLine;

        /** The limit passed, for a sitemap too large, too deep or with too many entries. */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its line as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * Why a sitemap was not written: the reason, and the entry at fault, counted from 0, or the
     * limit passed. It holds nothing of the entry. Only the extension makes one. Where the extension
     * carries `problem`, it explains itself as the problem its reader sees.
     */
    final class WriteError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly WriteReason $reason;

        /** Where the entry is in the list, counted from 0, for {@see WriteReason::Unwritable}. */
        public readonly ?int $entry;

        /** The most entries or bytes of a sitemap, for the other reasons. */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): WriteReason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * How much of a robots.txt and of a sitemap is read, and how much work one question of a
     * robots.txt may cost. A rule past its bounds is not read, and {@see Robots::$skipped} counts it;
     * a path past its bound, or a question that spends its steps, is answered as disallowed. A
     * sitemap past its bytes or its entries is refused whole. Every count of bytes is of UTF-8.
     */
    final class Limits
    {
        /** The most bytes of a robots.txt that are read, unless the limits say otherwise. */
        public const int BYTES = 512_000;

        /** The most rules of a robots.txt that are read, every group's together. */
        public const int RULES = 10_000;

        /** The most bytes of a rule's pattern, percent-encoded as it is matched. */
        public const int RULE_BYTES = 2048;

        /** The most wildcards of a rule. */
        public const int WILDCARDS = 16;

        /** The most bytes of a path asked about, percent-encoded as it is matched. */
        public const int PATH_BYTES = 4096;

        /** The most steps one question takes, every rule's together. */
        public const int STEPS = 1_000_000;

        /** The most bytes of a sitemap, as the sitemap protocol has it. */
        public const int SITEMAP_BYTES = 52_428_800;

        /** The most entries of a sitemap, as the sitemap protocol has it. */
        public const int ENTRIES = 50_000;

        /** The reader's own limits. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes of a robots.txt.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading at most `rules` rules of a robots.txt.
         *
         * @throws ValueError where `rules` is below 0
         */
        public function rules(int $rules): self
        {
        }

        /**
         * The same limits, reading a rule only where its pattern is at most `bytes` long.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function ruleBytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading a rule only where it has at most `wildcards` wildcards.
         *
         * @throws ValueError where `wildcards` is below 0
         */
        public function wildcards(int $wildcards): self
        {
        }

        /**
         * The same limits, disallowing a path longer than `bytes`.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function pathBytes(int $bytes): self
        {
        }

        /**
         * The same limits, a question taking at most `steps` steps of the matcher.
         *
         * @throws ValueError where `steps` is below 0
         */
        public function steps(int $steps): self
        {
        }

        /**
         * The same limits, refusing a sitemap of more than `bytes` bytes.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function sitemapBytes(int $bytes): self
        {
        }

        /**
         * The same limits, refusing a sitemap of more than `entries` entries.
         *
         * @throws ValueError where `entries` is below 0
         */
        public function entries(int $entries): self
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostRules(): int
        {
        }

        public function mostRuleBytes(): int
        {
        }

        public function mostWildcards(): int
        {
        }

        public function mostPathBytes(): int
        {
        }

        public function mostSteps(): int
        {
        }

        public function mostSitemapBytes(): int
        {
        }

        public function mostEntries(): int
        {
        }
    }

    /** A rule of a group: a path it allows or disallows. Only the extension makes one. */
    final class Rule
    {
        /** Whether it is an `Allow`, rather than a `Disallow`. */
        public readonly bool $allows;

        /** Its pattern as the file writes it, its white space trimmed. */
        public readonly string $pattern;

        /** The line of the file it is on, counted from 1. */
        public readonly int $line;

        private function __construct()
        {
        }
    }

    /** What a robots.txt says of a path, and why. Only the extension makes one. */
    final class Verdict
    {
        /** Whether the crawler may fetch the path. */
        public readonly bool $allowed;

        public readonly By $by;

        /** The rule that decided, for {@see By::Matched} alone. */
        public readonly ?Rule $rule;

        private function __construct()
        {
        }
    }

    /** The rules of a robots.txt that apply to one crawler, from {@see Robots::agent()}. */
    final class Agent
    {
        /** Whether a group names the crawler, rather than its rules being those of `*` alone. */
        public readonly bool $named;

        /**
         * How long to wait between two requests, in milliseconds: the largest crawl delay of the
         * groups that apply, or null where none says one.
         */
        public readonly ?int $crawlDelay;

        private function __construct()
        {
        }

        /**
         * What the rules say of `path`, the path of an address and its query, as the request asks
         * for it: `/shop/cart?id=1`. An empty path is `/`. The rule with the most bytes decides, and
         * an `Allow` wins a tie; each rule is matched with one place to go back to, within the
         * steps {@see Limits::mostSteps()} allows the question. A path is bytes, as a crawler lifts
         * it from a page, each piece that is not UTF-8 read as U+FFFD.
         */
        public function check(string $path): Verdict
        {
        }

        /** Whether the crawler may fetch `path`. */
        public function allows(string $path): bool
        {
        }
    }

    /**
     * A robots.txt, read as RFC 9309 reads it: its groups and their rules, the sitemaps it names, and
     * whether it was read at all. Only its factories make one.
     */
    final class Robots
    {
        public readonly Availability $availability;

        /** @var list<string> the addresses its `Sitemap` lines give, in order */
        public readonly array $sitemaps;

        /** Whether the text went on past {@see Limits::mostBytes()}, and was cut at its last whole line. */
        public readonly bool $cut;

        /** How many rules were not read, each past a bound of the limits. */
        public readonly int $skipped;

        private function __construct()
        {
        }

        /**
         * The robots.txt `text`, the bytes it was fetched as, read within `limits`. A byte order mark
         * is passed over, and bytes that are not UTF-8 are read as U+FFFD.
         */
        public static function read(string $text, ?Limits $limits = null): self
        {
        }

        /**
         * What the answer to `/robots.txt` says, by its `status` and its `text`: a 2xx is read, a 3xx
         * the caller did not follow to its end and a 4xx other than 429 are unavailable, and a 429, a
         * 5xx and any other number unreachable.
         */
        public static function answered(int $status, string $text, ?Limits $limits = null): self
        {
        }

        /** A robots.txt that got no answer at all: every path is disallowed. */
        public static function unreachable(): self
        {
        }

        /** A robots.txt there is none of: every path is allowed. */
        public static function unavailable(): self
        {
        }

        /**
         * The rules that apply to the crawler whose product token `agent` starts with, gathered as
         * `grouping` says, or as RFC 9309 gathers them where it says nothing. The token is bytes,
         * each piece that is not UTF-8 read as U+FFFD.
         */
        public function agent(string $agent, ?Grouping $grouping = null): Agent
        {
        }

        /** Whether the crawler `agent` may fetch `path`, the groups gathered as RFC 9309 gathers them. */
        public function allows(string $agent, string $path): bool
        {
        }
    }

    /**
     * An entry of a sitemap, a page, or of a sitemap index, a sitemap: its address and what the file
     * says of it, each text as the file writes it, its white space trimmed.
     */
    final class Entry
    {
        public readonly string $loc;

        public readonly ?string $lastmod;

        /** How often its page changes. An index does not write it. */
        public readonly ?string $changefreq;

        /** How its page ranks among the site's. An index does not write it. */
        public readonly ?string $priority;

        /** @var list<string> the addresses of the images on its page; an index does not write them */
        public readonly array $images;

        /** The entry of the address `loc`, which says nothing more. */
        public function __construct(string $loc)
        {
        }

        public function withLastmod(string $lastmod): self
        {
        }

        public function withChangefreq(string $changefreq): self
        {
        }

        public function withPriority(string $priority): self
        {
        }

        /** The same entry, with the address of an image on its page after the ones it has. */
        public function withImage(string $image): self
        {
        }
    }

    /**
     * A sitemap of pages, or a sitemap index of sitemaps, read from a site or to be written for one.
     * Only its factories make one.
     */
    final class Sitemap
    {
        /** The most entries of a sitemap that is written, as the protocol has it. */
        public const int MOST_ENTRIES = 50_000;

        /** The most bytes of a sitemap that is written, as the protocol has it: 50 MiB. */
        public const int MOST_SITEMAP_BYTES = 52_428_800;

        public readonly bool $isIndex;

        /** @var list<Entry> */
        public readonly array $entries;

        /** How many entries of the file had no address, and are none. */
        public readonly int $skipped;

        private function __construct()
        {
        }

        /**
         * The sitemap or sitemap index the bytes `bytes` are, read within `limits`, each element told
         * by its local name and no document type read.
         *
         * @throws SitemapError where the bytes are too many, not UTF-8 or not XML that is read, nest
         *                      too deep, are no sitemap, or hold more entries than the limits read
         */
        public static function read(string $bytes, ?Limits $limits = null): self
        {
        }

        /**
         * A sitemap of the pages `entries`, to be written.
         *
         * @param list<Entry> $entries
         * @throws TypeError where an entry is not an {@see Entry}
         */
        public static function urls(array $entries): self
        {
        }

        /**
         * A sitemap index of the sitemaps `entries`, to be written.
         *
         * @param list<Entry> $entries
         * @throws TypeError where an entry is not an {@see Entry}
         */
        public static function index(array $entries): self
        {
        }

        /**
         * Whether `entry`'s address is within the site of this sitemap, read from `url`, as the
         * sitemap protocol holds it: the same scheme, host and port, and for a page, a path under the
         * directory the sitemap is in; an index lists sitemaps anywhere on its site. An address or a
         * `url` that is no URL is within nothing. Reading keeps every entry, since a site's
         * robots.txt may name another's sitemap, so whoever fetches what it lists asks this first.
         */
        public function within(string $url, Entry $entry): bool
        {
        }

        /**
         * It, written as the sitemap protocol writes it, each address once and every text escaped so
         * that it reads back as it was given and closes no element.
         *
         * @throws WriteError where an entry holds a character no spelling makes XML, or the sitemap
         *                    would hold more entries or bytes than the protocol lets one hold
         */
        public function write(): string
        {
        }
    }
}
