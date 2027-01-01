<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crawl\Agent;
use Lunarlight\Crawl\Entry;
use Lunarlight\Crawl\Limits as CrawlLimits;
use Lunarlight\Crawl\Robots;
use Lunarlight\Crawl\Rule;
use Lunarlight\Crawl\Sitemap;
use Lunarlight\Crawl\SitemapError;
use Lunarlight\Crawl\Verdict;
use Lunarlight\Crawl\WriteError;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Shown;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Crawl\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class CrawlPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Crawl\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string|Shown}>
     */
    public static function made(): array
    {
        return [
            // A robots.txt and a sitemap are a site's public files, and what is read of them is
            // shown as it is. What is made here holds a credential only where nothing is read of it,
            // a comment, and a refusal shows nothing of what it refused.
            CrawlLimits::class => [static fn(): object => new CrawlLimits()],
            Robots::class => [static fn(): object => self::robots(), self::SHOWN],
            Agent::class => [static fn(): object => self::robots()->agent('x'), self::SHOWN],
            Verdict::class => [static fn(): object => self::robots()->agent('x')->check('/a'), self::SHOWN],
            Rule::class => [
                static fn(): object => Printing::present(self::robots()->agent('x')->check('/a')->rule),
                self::SHOWN,
            ],
            Entry::class => [
                static fn(): object => new Entry('https://example.com/'),
                new Shown('https://example.com/'),
            ],
            Sitemap::class => [
                static fn(): object => Sitemap::read(
                    '<!-- ' . self::SECRET . ' --><urlset><url><loc>/a</loc></url></urlset>',
                ),
                self::SHOWN,
            ],
            SitemapError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Sitemap::read('<rss>' . self::SECRET . '</rss>'),
                ),
                self::SHOWN,
            ],
            WriteError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Sitemap::urls([new Entry("/\u{1}" . self::SECRET)])->write(),
                ),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, Shown|string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A robots.txt whose one rule disallows `/a`, with a credential in a comment, which is not read. */
    private static function robots(): Robots
    {
        return Robots::read('# ' . self::SECRET . "\nUser-agent: *\nDisallow: /a\n");
    }
}
