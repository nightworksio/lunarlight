<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Json\JsonError;
use Lunarlight\Json\Reason;
use Lunarlight\JsonLd\Duration;
use Lunarlight\JsonLd\DurationError;
use Lunarlight\JsonLd\DurationReason;
use Lunarlight\JsonLd\Options;
use Lunarlight\JsonLd\Page;
use Lunarlight\JsonLd\Script;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * `Page`, `Block`, `Stop`, `Skipped`, `Node`, `Options`, `Duration`, `Script` and `DurationError` of
 * `Lunarlight\JsonLd\`, for what the vectors do not ask: the crate's bounds and words, what a
 * refusal holds, `json`'s `JsonError` for a text that is not JSON, the defaults a call leaves out, a
 * page that is not UTF-8, and a bound or a length of time that is none.
 */
final class JsonLdClassesTest extends TestCase
{
    private const string OPEN = '<script type="application/ld+json">';

    public function testTheBoundsAndTheWordsAreTheCrates(): void
    {
        $tables = Tables::of('jsonld');
        self::assertSame(
            [Options::HTML_DEPTH, Options::DEPTH, Page::TYPE, new Options()->vocabularyIris()],
            [$tables['HTML_DEPTH'], $tables['DEPTH'], $tables['TYPE'], $tables['VOCABULARIES']],
        );
        $refused = ['syntax' => 'PT', 'calendar' => 'P1Y', 'too_long' => 'PT9223372036854775807.9999999991S'];
        $kinds = $tables['DURATION_KINDS'];
        self::assertIsArray($kinds);
        self::assertSame(
            array_map(static fn(DurationReason $reason): string => $reason->value, DurationReason::cases()),
            array_map(static fn(mixed $kind): mixed => \is_array($kind) ? $kind[0] : null, $kinds),
        );
        foreach ($kinds as [$kind, $says]) {
            self::assertIsString($kind);
            $error = self::refusal(static fn(): mixed => Duration::read($refused[$kind]));
            self::assertInstanceOf(DurationError::class, $error);
            self::assertSame([$kind, DurationReason::from($kind), $says], [
                $error->kind(),
                $error->reason,
                $error->getMessage(),
            ]);
            self::assertSame($error->reason, $error->reason());
        }
    }

    public function testTheOptionsAreTheCratesOwnUntilSetAndEachIsSetAlone(): void
    {
        $options = new Options();
        self::assertSame(
            [512, 6, 1_048_576, 128],
            [$options->mostHtmlDepth(), $options->mostDepth(), $options->mostJsonBytes(), $options->mostJsonDepth()],
        );
        $set = $options->htmlDepth(3)->depth(0)->json(10, 2)->vocabularies(['https://example.com/vocab#']);
        self::assertSame(
            [3, 0, 10, 2, ['https://example.com/vocab#']],
            [
                $set->mostHtmlDepth(),
                $set->mostDepth(),
                $set->mostJsonBytes(),
                $set->mostJsonDepth(),
                $set->vocabularyIris(),
            ],
        );
        self::assertSame(6, $options->mostDepth());
        self::assertSame('Recipe', $options->term('https://schema.org/Recipe'));
        self::assertSame('schema:Recipe', $options->term('schema:Recipe'));
        self::assertSame('https://schema.org/Recipe', $options->vocabularies([])->term('https://schema.org/Recipe'));
        foreach ([
            static fn(): mixed => $options->htmlDepth(-1),
            static fn(): mixed => $options->depth(-1),
            static fn(): mixed => $options->json(-1, 1),
            static fn(): mixed => $options->json(1, -1),
        ] as $call) {
            self::assertInstanceOf(ValueError::class, self::refusal($call));
        }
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
        self::assertSame(6, $page->options()->mostDepth());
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
        $large = Page::read(self::OPEN . '[1, 2]</script>', new Options()->json(4, 8))->skipped();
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
            [1, '/a', ['a'], ['Thing', 'HowTo']],
            [$part->depth, $part->pointer(), $part->path(), $part->types()],
        );
        self::assertSame('{"@type":["Thing","https://schema.org/HowTo"]}', $part->json());
        self::assertCount(1, Page::read($html, new Options()->depth(0))->nodes());
        $listed = Page::read(self::OPEN . '[{"@graph":[{"x":1}]}]</script>')->nodes();
        self::assertSame([[0], [0, '@graph', 0]], [$listed[0]->path(), $listed[1]->path()]);
    }

    public function testAPageCutOrTooDeepStopsAndKeepsWhatCameBefore(): void
    {
        $html = self::OPEN . "[1]</script>\n<div><div><div>" . self::OPEN . '[2]</script>';
        $page = Page::read($html, new Options()->htmlDepth(2));
        self::assertCount(1, $page->blocks);
        self::assertNotNull($page->stop);
        self::assertSame(['too_deep', 58, 2], [$page->stop->kind(), $page->stop->at, $page->stop->pageLine]);
        $cut = Page::read('<div>' . self::OPEN . '</script><p');
        self::assertNotNull($cut->stop);
        self::assertSame(['syntax', 49], [$cut->stop->kind(), $cut->stop->at]);
        self::assertSame([[40, 40]], array_map(static fn($block): array => [$block->start, $block->end], $cut->blocks));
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

    public function testAScriptIsWrittenWithEveryLessThanSignEscapedAndOnlyFromJson(): void
    {
        $json = '{"reviewBody":"</script><!--"}';
        $text = '{"reviewBody":"\u003c/script>\u003c!--"}';
        self::assertSame($text, Script::text($json));
        self::assertSame(self::OPEN . $text . '</script>', Script::element($json));
        self::assertSame('[1]', Script::text("\u{feff}[1]"));
        $error = self::refusal(static fn(): mixed => Script::text("[1,\n2"));
        self::assertInstanceOf(JsonError::class, $error);
        self::assertInstanceOf(RuntimeException::class, $error);
        self::assertSame([Reason::End, 5, 2, null], [$error->reason, $error->at, $error->textLine, $error->limit]);
        self::assertSame('end', $error->kind());
        self::assertStringNotContainsString('[1', $error->getMessage());
        $deep = self::refusal(static fn(): mixed => Script::element('[[1]]', new Options()->json(64, 1)));
        self::assertInstanceOf(JsonError::class, $deep);
        self::assertSame([Reason::TooDeep, 1], [$deep->reason, $deep->limit]);
    }

    /** What `call` throws, or a failure where it throws nothing. */
    private static function refusal(\Closure $call): \Throwable
    {
        try {
            $call();
        } catch (\Throwable $thrown) {
            return $thrown;
        }
        self::fail('nothing was thrown');
    }
}
