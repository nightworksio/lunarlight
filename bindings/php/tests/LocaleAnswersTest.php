<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Direction;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * What each of the extension's locale classes answers, held to the value: every part of a tag,
 * what it is made into, its names and its direction, a range and what it matches, a header's
 * ranges, and each choice among tags, each with a value no default holds, so that a method that
 * answered anything else would be told apart.
 */
final class LocaleAnswersTest extends TestCase
{
    public function testTheBoundsAreTheEngines(): void
    {
        // Read as the extension registers them, and not as the stub declares them.
        self::assertSame(
            Tables::of('locale'),
            [
                'MOST_BYTES' => new ReflectionClassConstant(Tag::class, 'MOST_BYTES')->getValue(),
                'MOST_ENTRIES' => new ReflectionClassConstant(AcceptLanguage::class, 'MOST_ENTRIES')->getValue(),
            ],
        );
    }

    public function testATagSaysEachOfItsParts(): void
    {
        $tag = Tag::parse('sl-rozaj-biske-u-co-phonebk-x-mine');
        $chinese = Tag::parse('zh-yue-Hant-HK');

        self::assertSame(
            ['sl', null, null, null, ['rozaj', 'biske'], 'u-co-phonebk', 'x-mine'],
            [
                $tag->language(),
                $tag->extlang(),
                $tag->script(),
                $tag->region(),
                $tag->variants(),
                $tag->extensions(),
                $tag->privateUse(),
            ],
        );
        self::assertSame(
            ['zh', 'yue', 'Hant', 'HK', 'zh-yue-Hant-HK'],
            [$chinese->language(), $chinese->extlang(), $chinese->script(), $chinese->region(), (string) $chinese],
        );
    }

    public function testATagIsMadeIntoItsCanonicalItsLongestAndItsShortestForm(): void
    {
        self::assertSame('yue-Hant-HK', (string) Tag::parse('zh-yue-Hant-HK')->canonical());
        self::assertSame('sr-Cyrl-RS', (string) Tag::parse('sr')->maximize());
        self::assertSame('sr', (string) Tag::parse('sr-Cyrl-RS')->minimize());
    }

    public function testATagSaysItsNamesAndWhichWayItIsWritten(): void
    {
        $dutch = Tag::parse('nl');

        self::assertSame(['Dutch', 'Nederlands'], [$dutch->englishName(), $dutch->ownName()]);
        self::assertSame('nl', (string) Tag::named('nederlands'));
        self::assertSame([Direction::Ltr, Direction::Rtl], [$dutch->direction(), Tag::parse('he')->direction()]);
        self::assertSame('pt_BR', Spelling::Posix->write(Tag::parse('pt-BR')));
    }

    public function testATagSaysWhatIsKnownOfHowItsLanguageAddressesItsReader(): void
    {
        self::assertSame(['addressing' => 'one_way'], Tag::parse('en-GB')->addressing());
        self::assertSame(['addressing' => 'unknown'], Tag::parse('sv')->addressing());

        $dutch = Tag::parse('nl-BE')->addressing();
        self::assertSame('words', $dutch['addressing']);
        self::assertSame(['u', 'uw', 'uwe', 'uzelf'], array_column($dutch['formal'] ?? [], 'word'));
        self::assertSame(
            ['je', 'jij', 'jou', 'jouw', 'jouwe', 'jezelf', 'jullie'],
            array_column($dutch['informal'] ?? [], 'word'),
        );
        // Equal whatever order the engine writes a word's keys in.
        self::assertEquals(
            ['word' => 'Sie', 'exact' => true, 'ambiguous' => false, 'ambiguous_at_start' => true],
            (Tag::parse('de')->addressing()['formal'] ?? [])[0] ?? null,
        );
        self::assertEquals(
            ['word' => 'vous', 'exact' => false, 'ambiguous' => true, 'ambiguous_at_start' => false],
            (Tag::parse('fr')->addressing()['formal'] ?? [])[0] ?? null,
        );
    }

    public function testTheWordsOfAddressInATextAreToldWithTheirBytes(): void
    {
        $text = 'Sie haben für Sie, und du';
        $found = Tag::parse('de')->addressMarks($text);

        self::assertEquals(
            [
                'addressing' => 'words',
                'marks' => [
                    ['address' => 'formal', 'word' => 'Sie', 'ambiguous' => true, 'start' => 0, 'end' => 3],
                    ['address' => 'formal', 'word' => 'Sie', 'ambiguous' => false, 'start' => 15, 'end' => 18],
                    ['address' => 'informal', 'word' => 'du', 'ambiguous' => false, 'start' => 24, 'end' => 26],
                ],
            ],
            $found,
        );
        // A string is bytes, so a mark's place is the place of its word.
        $written = [];
        foreach ($found['marks'] ?? [] as $mark) {
            $written[] = substr($text, $mark['start'], $mark['end'] - $mark['start']);
        }
        self::assertSame(['Sie', 'Sie', 'du'], $written);
        self::assertEquals(['addressing' => 'words', 'marks' => []], Tag::parse('de')->addressMarks('durch'));
        self::assertSame(['addressing' => 'one_way'], Tag::parse('en')->addressMarks('you'));
        self::assertSame(['addressing' => 'unknown'], Tag::parse('sv')->addressMarks('du'));
    }

    public function testARangeSaysWhatItIsAndWhatItMatches(): void
    {
        // A wildcard past the first subtag matches what any does, so the range is written without it.
        $range = Range::parse('de-*-DE');

        self::assertSame(['de-DE', 'nl-BE'], [(string) $range, (string) Range::of(Tag::parse('nl-BE'))]);
        self::assertSame(
            [true, false],
            [$range->matches(Tag::parse('de-Latn-DE')), $range->matches(Tag::parse('de-CH'))],
        );
    }

    public function testAHeaderSaysWhatItAsksForAndRefuses(): void
    {
        $header = AcceptLanguage::read('fr-CH, fr;q=0.9, de;q=0, *;q=0.5');
        $available = [Tag::parse('de'), Tag::parse('fr')];

        self::assertSame(
            [['fr-CH', 'fr', '*'], ['de']],
            [array_map(strval(...), $header->ranges()), array_map(strval(...), $header->refused())],
        );
        self::assertSame($available[1], $header->lookup($available));
    }

    public function testEachChoiceAmongTagsAnswersTheTagsItWasHanded(): void
    {
        $available = [Tag::parse('de-DE'), Tag::parse('de-AT'), Tag::parse('fr')];
        $ranges = [Range::parse('de-AT'), Range::parse('fr')];

        self::assertSame([$available[1], $available[2]], Languages::filter($ranges, $available));
        self::assertSame($available[1], Languages::lookup($ranges, $available));
        self::assertSame(
            ['zh-Hant-TW', 'zh-Hant', 'zh'],
            array_map(strval(...), Languages::fallbacks([Tag::parse('zh-Hant-TW')])),
        );
        self::assertSame(['nl-BE-x-a', 'nl-BE', 'nl'], Languages::shortened('nl-BE-x-a'));
        self::assertSame([true, false], [Languages::isIso6391('nl'), Languages::isIso6391('nld')]);
    }
}
