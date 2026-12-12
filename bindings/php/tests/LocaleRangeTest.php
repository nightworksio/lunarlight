<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Native\Locale\Range;
use Lunarlight\Native\Locale\Tag;
use PHPUnit\Framework\TestCase;

/**
 * A range made of a tag, and which tags a range matches, by the example of extended filtering
 * RFC 4647 gives in 3.3.2.
 */
final class LocaleRangeTest extends TestCase
{
    public function testARangeOfATagIsTheTagAsItIsWritten(): void
    {
        self::assertSame('de-DE', (string) Range::of(Tag::parse('de-DE')));
        self::assertSame('en-US', (string) Range::of(Tag::parse('EN-us')));
    }

    public function testARangeMatchesTheTagsOfItsSubtagsInTheirOrderAndNoOthers(): void
    {
        $range = Range::of(Tag::parse('de-DE'));
        foreach (['de-DE', 'de-de', 'de-Latn-DE', 'de-Latf-DE', 'de-DE-x-goethe', 'de-Latn-DE-1996'] as $tag) {
            self::assertTrue($range->matches(Tag::parse($tag)), $tag);
        }
        foreach (['de', 'de-x-DE', 'de-Deva', 'fr-DE'] as $tag) {
            self::assertFalse($range->matches(Tag::parse($tag)), $tag);
        }
        self::assertTrue(Range::parse('de-*-DE')->matches(Tag::parse('de-Deva-DE')));
        self::assertTrue(Range::parse('*')->matches(Tag::parse('fr')));
    }
}
