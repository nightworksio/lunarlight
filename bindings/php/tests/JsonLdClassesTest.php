<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits as JsonLimits;
use Lunarlight\Json\Reason;
use Lunarlight\JsonLd\Block;
use Lunarlight\JsonLd\Duration;
use Lunarlight\JsonLd\DurationError;
use Lunarlight\JsonLd\DurationReason;
use Lunarlight\JsonLd\Limits;
use Lunarlight\JsonLd\Node;
use Lunarlight\JsonLd\Options;
use Lunarlight\JsonLd\Page;
use Lunarlight\JsonLd\Script;
use Lunarlight\JsonLd\Skipped;
use Lunarlight\JsonLd\Stop;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/**
 * `Page`, `Block`, `Stop`, `Skipped`, `Node`, `Limits`, `Options`, `Duration`, `Script` and `DurationError` of
 * `Lunarlight\JsonLd\`, for what the vectors do not ask: the crate's bounds and words, what a
 * refusal and a stop hold and explain, `json`'s `JsonError` for a text that is not JSON, the
 * defaults a call leaves out, a page that is not UTF-8, and a bound or a length of time that is
 * none.
 */
final class JsonLdClassesTest extends TestCase
{
    private const string OPEN = '<script type="application/ld+json">';

    public function testTheBoundsAndTheWordsAreTheCrates(): void
    {
        $tables = Tables::of('jsonld');
        self::assertSame(
            [
                [
                    'depth' => Limits::DEPTH,
                    'html_depth' => Limits::HTML_DEPTH,
                    'page_bytes' => Limits::PAGE_BYTES,
                ],
                Page::TYPE,
                new Options()->vocabularyIris(),
                (string) Duration::MOST_SECONDS,
            ],
            [
                $tables['LIMITS'],
                $tables['TYPE'],
                $tables['VOCABULARIES'],
                $tables['MOST_SECONDS'],
            ],
        );
        // Each kind of stop is one a page is stopped for.
        $stopped = [
            'too_large' => Page::read('<p>', new Options()->limits(new Limits()->pageBytes(1))),
            'too_deep' => Page::read('<div><div>', new Options()->limits(new Limits()->htmlDepth(1))),
            'syntax' => Page::read('<p'),
        ];
        $stops = $tables['STOP_KINDS'];
        self::assertIsArray($stops);
        foreach ($stops as $stop) {
            self::assertIsArray($stop);
            [$kind] = $stop;
            self::assertIsString($kind);
            self::assertSame($kind, $stopped[$kind]->stop?->kind());
        }
        self::assertSame(
            array_keys($stopped),
            array_map(static fn(mixed $stop): mixed => \is_array($stop) ? $stop[0] : null, $stops),
        );
        $refused = ['syntax' => 'PT', 'calendar' => 'P1Y', 'too_long' => 'PT9223372036854775807.9999999991S'];
        $kinds = $tables['DURATION_KINDS'];
        self::assertIsArray($kinds);
        self::assertSame(
            array_map(static fn(DurationReason $reason): string => $reason->value, DurationReason::cases()),
            array_map(static fn(mixed $kind): mixed => \is_array($kind) ? $kind[0] : null, $kinds),
        );
        foreach ($kinds as $named) {
            self::assertIsArray($named);
            [$kind, $says] = $named;
            self::assertIsString($kind);
            $error = self::refusal(static fn(): mixed => Duration::read($refused[$kind]));
            self::assertInstanceOf(DurationError::class, $error);
            self::assertSame([$kind, DurationReason::from($kind), $says], [
                $error->kind(),
                $error->reason,
                $error->getMessage(),
            ]);
            self::assertSame($error->reason, $error->reason());
            self::assertSame(['id' => 'jsonld.duration.' . $kind, 'arguments' => []], $error->said());
        }
    }

    public function testTheLimitsAreTheCratesOwnUntilSetAndEachIsSetAlone(): void
    {
        $limits = new Limits();
        self::assertSame(
            [10_485_760, 512, 6, 1_048_576, 128],
            [
                $limits->mostPageBytes(),
                $limits->mostHtmlDepth(),
                $limits->mostDepth(),
                $limits->jsonLimits()->mostBytes(),
                $limits->jsonLimits()->mostDepth(),
            ],
        );
        $set = $limits->pageBytes(100)->htmlDepth(3)->depth(0)->json(new JsonLimits()->bytes(10)->depth(2));
        self::assertSame(
            [100, 3, 0, 10, 2],
            [
                $set->mostPageBytes(),
                $set->mostHtmlDepth(),
                $set->mostDepth(),
                $set->jsonLimits()->mostBytes(),
                $set->jsonLimits()->mostDepth(),
            ],
        );
        self::assertSame([10_485_760, 6], [$limits->mostPageBytes(), $limits->mostDepth()]);
        foreach ([
            static fn(): mixed => $limits->pageBytes(-1),
            static fn(): mixed => $limits->htmlDepth(-1),
            static fn(): mixed => $limits->depth(-1),
        ] as $call) {
            self::assertInstanceOf(ValueError::class, self::refusal($call));
        }
    }

    public function testTheOptionsAreTheCratesOwnUntilSetAndEachIsSetAlone(): void
    {
        $options = new Options();
        self::assertSame(
            [10_485_760, ['https://schema.org/', 'http://schema.org/']],
            [$options->readWithin()->mostPageBytes(), $options->vocabularyIris()],
        );
        $set = $options->limits(new Limits()->depth(0))->vocabularies(['https://example.com/vocab#']);
        self::assertSame(
            [0, ['https://example.com/vocab#']],
            [$set->readWithin()->mostDepth(), $set->vocabularyIris()],
        );
        self::assertSame(6, $options->readWithin()->mostDepth());
        self::assertSame('Recipe', $options->term('https://schema.org/Recipe'));
        self::assertSame('schema:Recipe', $options->term('schema:Recipe'));
        self::assertSame('https://schema.org/Recipe', $options->vocabularies([])->term('https://schema.org/Recipe'));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::refusal(static fn(): mixed => $options->vocabularies([1])));
    }

    public function testAPageIsReadAsABrowserFindsItsBlocks(): void
    {
        $html = '<html><head>' . self::OPEN . '{"@type":"Recipe","a":{"@type":["Thing","https://schema.org/HowTo"]}}'
            . '</script>' . self::OPEN . '{"a":1,}</script></head></html>';
        $page = Page::read($html);
        self::assertNull($page->stop);
        self::assertCount(2, $page->blocks);
        self::assertSame([47, 116], [$page->blocks[0]->start, $page->blocks[0]->end]);
        self::assertSame(substr($html, 47, 116 - 47), $page->blocks[0]->text());
        self::assertSame(6, $page->options()->readWithin()->mostDepth());
        $skipped = $page->skipped();
        self::assertCount(1, $skipped);
        self::assertSame([1, Reason::Unexpected, 'unexpected', 7, 1, null], [
            $skipped[0]->block,
            $skipped[0]->reason,
            $skipped[0]->kind(),
            $skipped[0]->at,
            $skipped[0]->textLine,
            $skipped[0]->limit,
        ]);
        self::assertSame(Reason::Unexpected, $skipped[0]->reason());
        $later = Page::read(self::OPEN . "{\n\"a\":1,}</script>")->skipped();
        self::assertSame([8, 2], [$later[0]->at, $later[0]->textLine], 'a line is counted from 1');
        $json = new Limits()->json(new JsonLimits()->bytes(4)->depth(8));
        $large = Page::read(self::OPEN . '[1, 2]</script>', new Options()->limits($json))->skipped();
        self::assertSame([Reason::TooLarge, 4], [$large[0]->reason, $large[0]->limit]);
        $nodes = $page->nodes();
        self::assertCount(2, $nodes);
        [$recipe, $part] = $nodes;
        self::assertSame([0, 0, 0, 69, '', []], [
            $recipe->block,
            $recipe->depth,
            $recipe->start,
            $recipe->end,
            $recipe->pointer(),
            $recipe->path(),
        ]);
        self::assertSame(['Recipe'], $recipe->types());
        self::assertTrue($recipe->is('Recipe') && $recipe->is('http://schema.org/Recipe') && !$recipe->is('recipe'));
        self::assertSame(
            [1, 22, 68, '/a', ['a'], ['Thing', 'HowTo']],
            [$part->depth, $part->start, $part->end, $part->pointer(), $part->path(), $part->types()],
        );
        self::assertSame('{"@type":["Thing","https://schema.org/HowTo"]}', $part->json());
        self::assertCount(1, Page::read($html, new Options()->limits(new Limits()->depth(0)))->nodes());
        $listed = Page::read(self::OPEN . '[{"@graph":[{"x":1}]}]</script>')->nodes();
        self::assertSame([[0], [0, '@graph', 0]], [$listed[0]->path(), $listed[1]->path()]);
    }

    public function testAPageCutOrTooDeepStopsAndKeepsWhatCameBefore(): void
    {
        $html = self::OPEN . "[1]</script>\n<div><div><div>" . self::OPEN . '[2]</script>';
        $page = Page::read($html, new Options()->limits(new Limits()->htmlDepth(2)));
        self::assertCount(1, $page->blocks);
        self::assertNotNull($page->stop);
        self::assertSame(['too_deep', 58, 2], [$page->stop->kind(), $page->stop->at, $page->stop->pageLine]);
        $cut = Page::read('<div>' . self::OPEN . '</script><p');
        self::assertNotNull($cut->stop);
        self::assertSame(['syntax', 49, null], [$cut->stop->kind(), $cut->stop->at, $cut->stop->limit]);
        self::assertSame([[40, 40]], array_map(static fn($block): array => [$block->start, $block->end], $cut->blocks));
    }

    public function testAPagePastItsBytesIsNotRead(): void
    {
        $short = static fn(int $most): Options => new Options()->limits(new Limits()->pageBytes($most));
        $page = Page::read("a\nb\nc", $short(3));
        self::assertSame([], $page->blocks);
        self::assertNotNull($page->stop);
        self::assertSame(['too_large', 3, 2], [$page->stop->kind(), $page->stop->at, $page->stop->pageLine]);
        self::assertSame([], $page->skipped());
        self::assertNull(Page::read("a\nb\nc", $short(5))->stop);
        // The bound is held on the bytes the page was fetched as, not on its text as it is read, where
        // each byte that is not UTF-8 is the three of U+FFFD.
        self::assertNull(Page::read("\xff\xff<p>", $short(5))->stop);
        $cut = Page::read("\xff\xff<p>", $short(4));
        self::assertNotNull($cut->stop);
        self::assertSame(['too_large', 4], [$cut->stop->kind(), $cut->stop->at]);
        self::assertSame(4, $cut->options()->readWithin()->mostPageBytes());
        $read = Page::read(self::OPEN . '[1]</script>', $short(60));
        self::assertSame(60, $read->options()->readWithin()->mostPageBytes());
        self::assertCount(1, $read->blocks);
    }

    public function testAPageThatIsNotUtf8IsReadAsTheCrateReadsAText(): void
    {
        $page = Page::read("<p>\xff</p>" . self::OPEN . '{"a":"' . "\xe9" . '"}</script>');
        self::assertSame("{\"a\":\"\u{fffd}\"}", $page->blocks[0]->text());
        self::assertSame([], $page->skipped());
        // A place is told in the bytes the page was fetched as, not in its text as it is read.
        self::assertSame([43, 52], [$page->blocks[0]->start, $page->blocks[0]->end]);
        $cut = Page::read("<p>\xff\xfe</p><p");
        self::assertNotNull($cut->stop);
        self::assertSame(['syntax', 9, 1], [$cut->stop->kind(), $cut->stop->at, $cut->stop->pageLine]);
        $next = Page::read("\xff<p");
        self::assertNotNull($next->stop);
        self::assertSame(1, $next->stop->at);
    }

    public function testADurationIsReadAndWrittenExactly(): void
    {
        $read = Duration::read('p1w1dt1h1m1,5s');
        self::assertSame([694_861, 500_000_000], [$read->seconds, $read->nanoseconds]);
        self::assertSame('PT193H1M1.5S', $read->write());
        self::assertSame('PT0S', new Duration(0)->write());
        self::assertSame('PT0.000000001S', new Duration(0, 1)->write());
        $most = Duration::read('PT9223372036854775807.999999999S');
        self::assertSame([Duration::MOST_SECONDS, 999_999_999], [$most->seconds, $most->nanoseconds]);
        self::assertSame('PT2562047788015215H30M7.999999999S', $most->write());
        foreach ([
            static fn(): mixed => new Duration(-1),
            static fn(): mixed => new Duration(0, -1),
            static fn(): mixed => new Duration(0, 1_000_000_000),
        ] as $call) {
            self::assertInstanceOf(ValueError::class, self::refusal($call));
        }
    }

    public function testAReferenceInAStringOfJsonCannotEndTheString(): void
    {
        $forged = '{"@type":"Review","author":"x&quot;,&quot;@type&quot;:&quot;Admin"}';
        $page = Page::read(self::OPEN . $forged . '</script>');
        self::assertSame($forged, $page->blocks[0]->text());
        $nodes = $page->nodes();
        self::assertCount(1, $nodes);
        self::assertTrue($nodes[0]->is('Review') && !$nodes[0]->is('Admin'));
        $escaped = Page::read(self::OPEN . '{&quot;a&quot;:&quot;Tom &amp; Jerry&quot;}</script>');
        self::assertSame('{"a":"Tom & Jerry"}', $escaped->blocks[0]->text());
        $text = '{"@type":"Review","author":"x\u0026quot;,\u0026quot;@type\u0026quot;:\u0026quot;Admin"}';
        self::assertSame($text, Script::text($forged));
        $written = Page::read(Script::element($forged))->nodes();
        self::assertCount(1, $written);
        self::assertTrue($written[0]->is('Review') && !$written[0]->is('Admin'));
    }

    public function testAScriptIsWrittenWithEveryLessThanSignEscapedAndOnlyFromJson(): void
    {
        $json = '{"reviewBody":"</script><!--"}';
        $text = '{"reviewBody":"\u003c/script>\u003c!--"}';
        self::assertSame($text, Script::text($json));
        self::assertSame(self::OPEN . $text . '</script>', Script::element($json));
        self::assertSame('[1]', Script::text("\u{feff}[1]"));
        $error = self::refusal(static fn(): mixed => Script::text("[1,\n2"));
        self::assertInstanceOf(JsonError::class, $error);
        self::assertSame([Reason::End, 5, 2, null], [$error->reason, $error->at, $error->textLine, $error->limit]);
        self::assertSame('end', $error->kind());
        self::assertStringNotContainsString('[1', $error->getMessage());
        $deep = self::refusal(static fn(): mixed => Script::element('[[1]]', new JsonLimits()->bytes(64)->depth(1)));
        self::assertInstanceOf(JsonError::class, $deep);
        self::assertSame([Reason::TooDeep, 1], [$deep->reason, $deep->limit]);
    }

    /** @return array<string, array{string, string}> */
    public static function durations(): array
    {
        return [
            'syntax' => ['PT', 'Write it as ISO 8601 writes a duration, such as PT1H30M or P1DT2H.'],
            'calendar' => ['P1Y', 'Give it in weeks, days, hours, minutes and seconds, which each have one length.'],
            'too_long' => ['PT9223372036854775807.9999999991S', 'Give a duration shorter than 292 billion years.'],
        ];
    }

    #[DataProvider('durations')]
    public function testEachDurationRefusedExplainsItselfAsTheCrateDoes(string $text, string $todo): void
    {
        $refused = self::refusal(static fn(): Duration => Duration::read($text));
        self::assertInstanceOf(DurationError::class, $refused);
        $explained = self::explain($refused, self::code());

        self::assertSame(
            [
                'ACME_E0013',
                'The duration is not valid.',
                'No length of time was taken from it.',
                $todo,
                $refused->getMessage(),
            ],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
    }

    /** @return array<string, array{string, Options, string, string, string}> */
    public static function stops(): array
    {
        $cut = 'The data the page holds before that point was read, and none after it.';

        return [
            'too_large' => [
                "a\nb\nc",
                new Options()->limits(new Limits()->pageBytes(3)),
                'None of the page was read.',
                'Check that the address is the page you meant, or raise the limit of its bytes if it is.',
                'line 2: the page is larger than 3 bytes',
            ],
            'too_deep' => [
                "<p>\n<div><div><div>",
                new Options()->limits(new Limits()->htmlDepth(2)),
                $cut,
                'Check that the address is the page you meant, or raise the limit of its depth if it is.',
                'line 2: the page nests its elements deeper than 2',
            ],
            'syntax' => [
                "<p>\n<a",
                new Options(),
                $cut,
                'Fetch the page again, whole: it ends inside a tag.',
                'line 2: the page ends inside a tag',
            ],
        ];
    }

    #[DataProvider('stops')]
    public function testEachStopExplainsItselfAsTheCrateDoes(
        string $html,
        Options $options,
        string $means,
        string $todo,
        string $detail,
    ): void {
        $stop = Page::read($html, $options)->stop;
        self::assertNotNull($stop);
        $explained = self::explain($stop, self::code());

        self::assertSame(
            ['ACME_E0013', 'The page was not read to its end.', $means, $todo, $detail],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $classes = [
            Page::class,
            Block::class,
            Stop::class,
            Skipped::class,
            Node::class,
            Script::class,
            DurationError::class,
        ];
        foreach ($classes as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** The code each refusal and stop here is explained as. */
    private static function code(): Code
    {
        return Code::declare('ACME_E0013', 422, 'No data', 'Send another page.', 'https://acme.example/errors');
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explain(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** What `call` throws, or a failure where it throws nothing. */
    private static function refusal(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }
        self::fail('nothing was thrown');
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        return self::refusal(static function () use ($class): void {
            new $class();
        })->getMessage();
    }
}
