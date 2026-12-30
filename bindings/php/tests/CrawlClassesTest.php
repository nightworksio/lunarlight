<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Crawl\Agent;
use Lunarlight\Crawl\Availability;
use Lunarlight\Crawl\By;
use Lunarlight\Crawl\Entry;
use Lunarlight\Crawl\Grouping;
use Lunarlight\Crawl\Limits;
use Lunarlight\Crawl\Reason;
use Lunarlight\Crawl\Robots;
use Lunarlight\Crawl\Rule;
use Lunarlight\Crawl\Sitemap;
use Lunarlight\Crawl\SitemapError;
use Lunarlight\Crawl\Verdict;
use Lunarlight\Crawl\WriteError;
use Lunarlight\Crawl\WriteReason;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use TypeError;
use ValueError;

/**
 * `Robots`, `Agent`, `Verdict`, `Rule`, `Limits`, `Sitemap`, `Entry`, `SitemapError` and `WriteError`
 * of `Lunarlight\Crawl\`, for what the vectors do not ask: the crate's bounds and words, what a
 * refusal holds and explains, the defaults a call leaves out, a robots.txt that is not UTF-8 and a status that is
 * no status, and an entry that is not one.
 */
final class CrawlClassesTest extends TestCase
{
    public function testTheBoundsAndTheWordsAreTheCrates(): void
    {
        $tables = Tables::of('crawl');
        self::assertSame(
            [
                Limits::MOST_BYTES,
                Limits::MOST_RULES,
                Limits::MOST_RULE_BYTES,
                Limits::MOST_WILDCARDS,
                Limits::MOST_PATH_BYTES,
                Limits::MOST_STEPS,
                Limits::MOST_SITEMAP_BYTES,
                Limits::MOST_ENTRIES,
            ],
            [
                $tables['MOST_BYTES'],
                $tables['MOST_RULES'],
                $tables['MOST_RULE_BYTES'],
                $tables['MOST_WILDCARDS'],
                $tables['MOST_PATH_BYTES'],
                $tables['MOST_STEPS'],
                $tables['MOST_SITEMAP_BYTES'],
                $tables['MOST_ENTRIES'],
            ],
        );
        $kinds = $tables['KINDS'];
        self::assertIsArray($kinds);
        self::assertSame(
            array_map(static fn(Reason $reason): string => $reason->value, Reason::cases()),
            array_map(static fn(mixed $kind): mixed => \is_array($kind) ? $kind[0] ?? null : null, $kinds),
        );
        self::assertSame(
            array_map(static fn(WriteReason $reason): string => $reason->value, WriteReason::cases()),
            $tables['WRITE_KINDS'],
        );
        $limits = new Limits();
        self::assertSame(
            [
                Limits::MOST_BYTES,
                Limits::MOST_RULES,
                Limits::MOST_RULE_BYTES,
                Limits::MOST_WILDCARDS,
                Limits::MOST_PATH_BYTES,
                Limits::MOST_STEPS,
                Limits::MOST_SITEMAP_BYTES,
                Limits::MOST_ENTRIES,
            ],
            self::bounds($limits),
        );
        $limits = $limits->bytes(1)->rules(2)->ruleBytes(3)->wildcards(4)->pathBytes(5)->steps(6)
            ->sitemapBytes(7)->entries(8);
        self::assertSame([1, 2, 3, 4, 5, 6, 7, 8], self::bounds($limits));
    }

    /** @return list<int> */
    private static function bounds(Limits $limits): array
    {
        return [
            $limits->mostBytes(),
            $limits->mostRules(),
            $limits->mostRuleBytes(),
            $limits->mostWildcards(),
            $limits->mostPathBytes(),
            $limits->mostSteps(),
            $limits->mostSitemapBytes(),
            $limits->mostEntries(),
        ];
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function belowZero(): array
    {
        return [
            'bytes' => [static fn(): Limits => new Limits()->bytes(-1)],
            'rules' => [static fn(): Limits => new Limits()->rules(-1)],
            'rule bytes' => [static fn(): Limits => new Limits()->ruleBytes(-1)],
            'wildcards' => [static fn(): Limits => new Limits()->wildcards(-1)],
            'path bytes' => [static fn(): Limits => new Limits()->pathBytes(-1)],
            'steps' => [static fn(): Limits => new Limits()->steps(-1)],
            'sitemap bytes' => [static fn(): Limits => new Limits()->sitemapBytes(-1)],
            'entries' => [static fn(): Limits => new Limits()->entries(-1)],
        ];
    }

    /** @param Closure(): mixed $limited */
    #[DataProvider('belowZero')]
    public function testALimitBelowZeroIsAValueError(Closure $limited): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a limit is a count from 0, not -1');
        $limited();
    }

    public function testARobotsTxtSaysWhatItSaysOfEachPath(): void
    {
        $robots = Robots::read(
            "User-agent: friendly\nAllow: /recipes/\n\nUser-agent: *\nDisallow: /\nCrawl-delay: 2.5\n"
                . "Sitemap: https://example.com/sitemap.xml\n",
        );
        self::assertSame(Availability::Read, $robots->availability);
        self::assertSame(['https://example.com/sitemap.xml'], $robots->sitemaps);
        self::assertFalse($robots->cut);
        self::assertSame(0, $robots->skipped);
        // The groups are gathered as RFC 9309 gathers them, unless the call says otherwise.
        $named = $robots->agent('Friendly/1.0 (+https://example.com/bot)');
        self::assertTrue($named->named);
        self::assertNull($named->crawlDelay);
        self::assertTrue($named->allows('/private'));
        $merged = $robots->agent('friendly', Grouping::Merged);
        self::assertSame(2500, $merged->crawlDelay);
        self::assertFalse($merged->allows('/private'));
        $verdict = $merged->check('/recipes/soup');
        self::assertTrue($verdict->allowed);
        self::assertSame(By::Matched, $verdict->by);
        $rule = $verdict->rule;
        self::assertNotNull($rule);
        self::assertSame([true, '/recipes/', 2], [$rule->allows, $rule->pattern, $rule->line]);
        $other = $robots->agent('other');
        self::assertFalse($other->named);
        self::assertSame(2500, $other->crawlDelay);
        $unmatched = $named->check('/');
        self::assertSame([true, By::Unmatched, null], [$unmatched->allowed, $unmatched->by, $unmatched->rule]);
        self::assertFalse($robots->allows('other', '/recipes/soup'));
        self::assertTrue($robots->allows('friendly', '/recipes/soup'));
        self::assertSame(By::RobotsTxt, $other->check('/robots.txt')->by);
    }

    public function testABoundPassedDisallows(): void
    {
        $robots = Robots::read("User-agent: *\nDisallow: /a\nAllow: /ab\nDisallow: /toolong\n", new Limits()
            ->ruleBytes(3)->pathBytes(8)->steps(5));
        self::assertSame(1, $robots->skipped);
        $agent = $robots->agent('x');
        self::assertSame(By::Spent, $agent->check('/ab')->by);
        self::assertSame(By::TooLong, $agent->check('/' . str_repeat('b', 8))->by);
        self::assertSame(By::Matched, $robots->agent('x')->check('/a')->by);
        $cut = Robots::read("User-agent: *\nDisallow: /admin\n", new Limits()->bytes(20));
        self::assertTrue($cut->cut);
        self::assertTrue($cut->allows('x', '/admin'));
    }

    public function testTheStatusSaysWhatAMissingFileMeans(): void
    {
        $disallowing = "User-agent: *\nDisallow: /\n";
        self::assertSame(Availability::Read, Robots::answered(200, $disallowing)->availability);
        self::assertFalse(Robots::answered(204, $disallowing, new Limits())->allows('x', '/'));
        $missing = Robots::answered(404, $disallowing);
        self::assertSame(Availability::Unavailable, $missing->availability);
        $verdict = $missing->agent('x')->check('/');
        self::assertSame([true, By::Unavailable], [$verdict->allowed, $verdict->by]);
        foreach ([429, 503, 99, -1, 65_536, PHP_INT_MAX] as $status) {
            $robots = Robots::answered($status, $disallowing);
            self::assertSame(Availability::Unreachable, $robots->availability, (string) $status);
            self::assertSame(By::Unreachable, $robots->agent('x')->check('/')->by);
        }
        self::assertSame(Availability::Unreachable, Robots::unreachable()->availability);
        self::assertFalse(Robots::unreachable()->allows('x', '/'));
        self::assertSame(Availability::Unavailable, Robots::unavailable()->availability);
        self::assertTrue(Robots::unavailable()->allows('x', '/'));
    }

    public function testARobotsTxtThatIsNotUtf8IsReadAsFarAsItIs(): void
    {
        $robots = Robots::read("\xEF\xBB\xBFUser-agent: *\nDisallow: /\xFF\nDisallow: /b\n");
        self::assertFalse($robots->allows('x', '/b'));
        self::assertTrue($robots->allows('x', '/a'));
        self::assertFalse($robots->allows('x', "/\u{FFFD}"));
    }

    public function testAPathOrAnAgentThatIsNotUtf8IsReadAsTheFileIs(): void
    {
        $robots = Robots::read("User-agent: *\nDisallow: /\xFF\n");
        // A path lifted from a page, and a token, are bytes, each piece that is not UTF-8 read as U+FFFD.
        self::assertFalse($robots->allows("x\xFF", "/\xFF"));
        self::assertTrue($robots->allows("x\xFF", '/a'));
        $agent = $robots->agent("x\xFF");
        self::assertFalse($agent->allows("/\xFF/a"));
        self::assertSame(By::Matched, $agent->check("/\xFF")->by);
    }

    public function testASitemapIsReadAndWritten(): void
    {
        $entry = new Entry('https://example.com/a?x=1&y=2')
            ->withLastmod('2026-11-23')
            ->withChangefreq('weekly')
            ->withPriority('0.8')
            ->withImage('https://cdn.example.com/a.jpg');
        self::assertSame(
            ['https://example.com/a?x=1&y=2', '2026-11-23', 'weekly', '0.8', ['https://cdn.example.com/a.jpg']],
            [$entry->loc, $entry->lastmod, $entry->changefreq, $entry->priority, $entry->images],
        );
        $bare = new Entry('https://example.com/b');
        self::assertSame([null, null, null, []], [$bare->lastmod, $bare->changefreq, $bare->priority, $bare->images]);
        $sitemap = Sitemap::urls([$entry, $bare, $entry]);
        self::assertFalse($sitemap->isIndex);
        self::assertSame(0, $sitemap->skipped);
        $written = $sitemap->write();
        self::assertStringContainsString('a?x=1&amp;y=2', $written);
        $read = Sitemap::read($written);
        self::assertSame(['https://example.com/a?x=1&y=2', 'https://example.com/b'], array_map(
            static fn(Entry $read): string => $read->loc,
            $read->entries,
        ));
        self::assertSame(['https://cdn.example.com/a.jpg'], $read->entries[0]->images ?? null);
        $index = Sitemap::index([$entry]);
        self::assertTrue($index->isIndex);
        self::assertTrue(Sitemap::read($index->write(), new Limits())->isIndex);
        self::assertSame(1, Sitemap::read('<urlset><url/><url><loc>/a</loc></url></urlset>')->skipped);
    }

    public function testASitemapTellsWhetherAnAddressIsWithinItsSite(): void
    {
        $url = 'https://shop.example/catalog/sitemap.xml';
        $page = new Entry('https://shop.example/blog/a');
        self::assertTrue(Sitemap::urls([])->within($url, new Entry('https://shop.example/catalog/a')));
        self::assertFalse(Sitemap::urls([])->within($url, $page));
        self::assertTrue(Sitemap::index([])->within($url, $page));
        self::assertFalse(Sitemap::index([])->within($url, new Entry('https://cdn.example/s.xml')));
        self::assertFalse(Sitemap::urls([])->within('not a url', $page));
    }

    public function testAnEntryThatIsNoneIsATypeError(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('an Entry was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Sitemap::urls([new Entry('/a'), new stdClass()]);
    }

    public function testAnIndexOfWhatIsNoEntryIsATypeError(): void
    {
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Sitemap::index(['/a']);
    }

    public function testARefusedSitemapSaysWhyAndWhereAndNothingOfIt(): void
    {
        $text = "<urlset>\n<url><loc>/a</loc></url>\n<url><loc>/b</loc></url></urlset>";
        $many = self::refused(static fn(): mixed => Sitemap::read($text, new Limits()->entries(1)));
        self::assertSame(
            [Reason::TooMany, Reason::TooMany, 'too_many', strpos($text, "<url><loc>/b"), 3, 1],
            [$many->reason, $many->reason(), $many->kind(), $many->at, $many->sitemapLine, $many->limit],
        );
        self::assertSame('line 3: the sitemap holds more entries than are read', $many->getMessage());
        self::assertSame(
            [
                'id' => 'lines.on_line',
                'arguments' => ['line' => 3, 'fault' => ['id' => 'crawl.kind.too_many', 'arguments' => []]],
            ],
            $many->said(),
        );
        $large = self::refused(static fn(): mixed => Sitemap::read($text, new Limits()->sitemapBytes(4)));
        self::assertSame([Reason::TooLarge, 4, 4], [$large->reason, $large->at, $large->limit]);
        $encoding = self::refused(static fn(): mixed => Sitemap::read("<urlset>\xFF</urlset>"));
        self::assertSame(
            [Reason::Encoding, 8, 1, null],
            [$encoding->reason, $encoding->at, $encoding->sitemapLine, $encoding->limit],
        );
        $feed = self::refused(static fn(): mixed => Sitemap::read("\n<rss/>"));
        self::assertSame(
            [Reason::NotASitemap, 'not_a_sitemap', 1, 2],
            [$feed->reason, $feed->kind(), $feed->at, $feed->sitemapLine],
        );
        $deep = self::refused(static fn(): mixed => Sitemap::read(
            '<urlset><url>' . str_repeat('<a>', 15) . str_repeat('</a>', 15) . '</url></urlset>',
        ));
        self::assertSame([Reason::TooDeep, 16], [$deep->reason, $deep->limit]);
        $typed = self::refused(static fn(): mixed => Sitemap::read('<!DOCTYPE urlset><urlset/>'));
        self::assertSame(Reason::Xml, $typed->reason);
    }

    public function testASitemapNotWrittenSaysWhyAndWhichEntry(): void
    {
        $unwritable = self::unwritten(Sitemap::urls([new Entry('/a'), new Entry('/b')->withImage("\u{FFFE}")]));
        self::assertSame(
            [WriteReason::Unwritable, WriteReason::Unwritable, 'unwritable', 1, null],
            [$unwritable->reason, $unwritable->reason(), $unwritable->kind(), $unwritable->entry, $unwritable->limit],
        );
        self::assertSame('entry 1 holds a character XML cannot hold', $unwritable->getMessage());
        self::assertSame(['id' => 'crawl.write.unwritable', 'arguments' => ['entry' => 1]], $unwritable->said());
        $entries = array_map(static fn(int $at): Entry => new Entry("/{$at}"), range(0, Limits::MOST_ENTRIES));
        $many = self::unwritten(Sitemap::urls($entries));
        self::assertSame(
            [WriteReason::TooMany, WriteReason::TooMany, 'too_many', null, Limits::MOST_ENTRIES],
            [$many->reason, $many->reason(), $many->kind(), $many->entry, $many->limit],
        );
        $long = str_repeat('x', intdiv(Limits::MOST_SITEMAP_BYTES, 1000));
        $large = self::unwritten(Sitemap::urls(array_map(
            static fn(int $at): Entry => new Entry("/{$at}/{$long}"),
            range(1, 1000),
        )));
        self::assertSame(
            [WriteReason::TooLarge, WriteReason::TooLarge, null, Limits::MOST_SITEMAP_BYTES],
            [$large->reason, $large->reason(), $large->entry, $large->limit],
        );
        self::assertSame('a sitemap is at most 52428800 bytes', $large->getMessage());
        self::assertSame(
            ['id' => 'crawl.write.too_large', 'arguments' => ['limit' => Limits::MOST_SITEMAP_BYTES]],
            $large->said(),
        );
    }

    /** @return array<string, array{Closure(): mixed, string, string, string}> */
    public static function explained(): array
    {
        $unread = 'Nothing in the file was read.';
        $larger = 'The file is larger in one place than this application reads.';
        $read = 'The sitemap cannot be read.';
        $meant = 'Check that the address is the sitemap you meant, or raise the limit if it is.';

        return [
            'too_large' => [
                static fn(): mixed => Sitemap::read('<urlset/>', new Limits()->sitemapBytes(2)),
                $read,
                $larger,
                $meant,
            ],
            'encoding' => [
                static fn(): mixed => Sitemap::read("<urlset>\xFF</urlset>"),
                $read,
                $unread,
                "Ask the site's owner to write it in UTF-8, as the sitemap protocol asks.",
            ],
            'xml' => [
                static fn(): mixed => Sitemap::read('<urlset></url>'),
                $read,
                $unread,
                'Check the file at that line, or ask for a copy that is whole.',
            ],
            'too_deep' => [
                static fn(): mixed => Sitemap::read(
                    '<urlset><url>' . str_repeat('<a>', 15) . str_repeat('</a>', 15) . '</url></urlset>',
                ),
                $read,
                $larger,
                $meant,
            ],
            'not_a_sitemap' => [
                static fn(): mixed => Sitemap::read('<html/>'),
                'The address does not answer with a sitemap.',
                $unread,
                "Check that the address is the sitemap's, and not a page of its site.",
            ],
            'too_many' => [
                static fn(): mixed => Sitemap::read('<urlset><url/></urlset>', new Limits()->entries(0)),
                $read,
                $larger,
                $meant,
            ],
        ];
    }

    /** @param Closure(): mixed $read */
    #[DataProvider('explained')]
    public function testEachRefusalExplainsItselfAsTheCrateDoes(
        Closure $read,
        string $what,
        string $means,
        string $todo,
    ): void {
        $refused = self::refused($read);
        $explained = self::explain($refused, self::code());

        self::assertSame(
            ['ACME_E0012', $what, $means, $todo, $refused->getMessage()],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
        self::assertStringStartsWith('line ', (string) $explained->detail());
    }

    public function testASitemapNotWrittenExplainsItselfAsTheCrateDoes(): void
    {
        $unwritten = 'No sitemap was written.';
        $larger = 'The sitemap is larger than one sitemap may be.';
        $split = 'Split the entries over several sitemaps, and list those in a sitemap index.';
        $long = str_repeat('x', intdiv(Limits::MOST_SITEMAP_BYTES, 1000));
        $refusals = [
            [
                self::unwritten(Sitemap::urls([new Entry("/\u{1}")])),
                'An entry of the sitemap cannot be written in XML.',
                "Take the control character out of the entry's address or dates.",
            ],
            [
                self::unwritten(Sitemap::urls(array_map(
                    static fn(int $at): Entry => new Entry("/{$at}"),
                    range(0, Limits::MOST_ENTRIES),
                ))),
                $larger,
                $split,
            ],
            [
                self::unwritten(Sitemap::urls(array_map(
                    static fn(int $at): Entry => new Entry("/{$at}/{$long}"),
                    range(1, 1000),
                ))),
                $larger,
                $split,
            ],
        ];

        foreach ($refusals as [$refused, $what, $todo]) {
            $explained = self::explain($refused, self::code());
            self::assertSame(
                ['ACME_E0012', $what, $unwritten, $todo, $refused->getMessage()],
                [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
                $refused->kind(),
            );
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $classes = [
            Rule::class,
            Verdict::class,
            Agent::class,
            Robots::class,
            Sitemap::class,
            SitemapError::class,
            WriteError::class,
        ];
        foreach ($classes as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }
        self::fail("{$class} was made");
    }

    /** The code each refusal here is explained as. */
    private static function code(): Code
    {
        return Code::declare('ACME_E0012', 422, 'No sitemap', 'Send another address.', 'https://acme.example/errors');
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explain(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** @param Closure(): mixed $read */
    private static function refused(Closure $read): SitemapError
    {
        try {
            $read();
        } catch (SitemapError $refused) {
            return $refused;
        }
        self::fail('the sitemap was read');
    }

    private static function unwritten(Sitemap $sitemap): WriteError
    {
        try {
            $sitemap->write();
        } catch (WriteError $refused) {
            return $refused;
        }
        self::fail('the sitemap was written');
    }
}
