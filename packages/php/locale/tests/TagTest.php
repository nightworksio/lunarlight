<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Tests;

use Lunarlight\Bytes\Extension;
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Direction;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Tools\Files;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask: the API around the answers, and the edges between them. */
final class TagTest extends TestCase
{
    /** @return iterable<array{string}> */
    public static function data(): iterable
    {
        yield ['canonical.txt'];
        yield ['subtags.txt'];
        yield ['likely.txt'];
        yield ['aliases.txt'];
        yield ['names.txt'];
    }

    #[DataProvider('data')]
    public function testTheRegistryIsTheRustCratesByteForByte(string $file): void
    {
        self::assertSame(
            Files::read(Files::repository("crates/lunarlight-locale/data/{$file}")),
            Files::read(\dirname(__DIR__) . "/data/{$file}"),
        );
    }

    public function testATagIsReadInAnyCaseAndWrittenInOne(): void
    {
        $tag = Tag::parse('ZH-hant-tw');
        self::assertSame('zh-Hant-TW', (string) $tag);
        self::assertSame(['zh', null, 'Hant', 'TW', [], null, null], [
            $tag->language(), $tag->extlang(), $tag->script(), $tag->region(), $tag->variants(), $tag->extensions(),
            $tag->privateUse(),
        ]);
        self::assertSame('x-ours', Tag::parse('X-Ours')->privateUse());
        self::assertSame('de-CH-1901-fonipa-a-bb-x-cc', (string) Tag::parse('DE-ch-1901-FONIPA-A-BB-X-CC'));
        self::assertSame('ja-alalc97', (string) Tag::parse('JA-HEPLOC')->canonical());
        self::assertNull(Tag::parse('i-klingon')->privateUse());
        // What only this package's own reading has, which the extension's tag needs not.
        self::assertNull(Tag::read('ZH-hant-tw')->rest());
        self::assertSame('x-ours', Tag::read('x-ours')->rest());
        self::assertSame('i-klingon', Tag::read('i-klingon')->rest());
    }

    public function testEachErrorSaysWhatIsWrongWithoutTrustingTheText(): void
    {
        self::assertSame(
            [Fault::TooLong, null, 'the language tag is longer than 128 bytes'],
            self::refused(str_repeat('a', 129)),
        );
        self::assertSame('aaaa', (string) Tag::parse(str_repeat('a', 4)));
        self::assertSame(128, \strlen((string) Tag::parse('x' . str_repeat('-a', 62) . '-aa')));
        self::assertSame(
            [Fault::Malformed, "nl_BE\u{1b}/", '"nl_BE\u{1b}/" cannot be where it is in a language tag'],
            self::refused("nl_BE\u{1b}/"),
        );
        $repeated = self::refused('de-1996-1996');
        self::assertSame([Fault::Repeated, '1996', '"1996" is in the language tag twice'], $repeated);
        self::assertSame(
            [Fault::Repeated, 'fonipa'],
            \array_slice(self::refused('de-fonipa-FONIPA'), 0, 2),
            'in any case',
        );
        self::assertSame([Fault::Repeated, 'a'], \array_slice(self::refused('en-a-bb-A-cc'), 0, 2));
        self::assertSame([Fault::NotUtf8, null, 'the language tag is not UTF-8'], self::refused("\xFF"));
        self::assertSame(Fault::NotUtf8, self::refused("nl-\xFFBE")[0]);
        self::assertSame(Fault::NotUtf8, self::refused(str_repeat("\xFF", Tag::MOST_BYTES))[0]);
        self::assertSame(Fault::TooLong, self::refused(str_repeat("\xFF", Tag::MOST_BYTES + 1))[0], 'the length first');
        self::assertSame(Fault::Malformed, self::refused('é')[0], 'text that is no tag');
        // A subtag is quoted as Rust's `{:?}` quotes it, so the message is the crate's byte for byte.
        foreach (
            [
                "en-\u{e9}" => "\"\u{e9}\"",
                "en-\x01" => '"\u{1}"',
                'en-a/b' => '"a/b"',
                "en-\u{2028}" => '"\u{2028}"',
                "en-\x7f" => '"\u{7f}"',
                'en-"\\' => '"\"\\\\"',
            ] as $text => $quoted
        ) {
            [$fault, , $message] = self::refused($text);
            self::assertSame(Fault::Malformed, $fault);
            self::assertSame("{$quoted} cannot be where it is in a language tag", $message);
        }
        try {
            Tag::parse('en-UK')->validate();
            self::fail('it is valid');
        } catch (TagError $error) {
            self::assertSame(
                [Fault::Unregistered, 'UK', '"UK" is not in the registry of language subtags'],
                [$error->fault, $error->subtag, $error->getMessage()],
            );
        }
    }

    /** @return iterable<array{string, string}> */
    public static function endedByALineFeed(): iterable
    {
        yield ["en-US\n", "US\n"];
        yield ["de-1996\n", "1996\n"];
        yield ["en-a\n-bcd", "a\n"];
        yield ["en-a-bc\n", 'a'];
        yield ["en-x-bc\n", 'x'];
    }

    #[DataProvider('endedByALineFeed')]
    public function testALineFeedAfterASubtagIsNoPartOfIt(string $text, string $subtag): void
    {
        self::assertSame([Fault::Malformed, $subtag], \array_slice(self::refused($text), 0, 2));
    }

    /** @return iterable<array{string, string}> */
    public static function unregistered(): iterable
    {
        yield ['en-Abcd', 'Abcd'];
        yield ['en-1234', '1234'];
        yield ['zzz-US', 'zzz'];
        yield ['zzz', 'zzz'];
        yield ['abcde', 'abcde'];
        yield ['en-yue', 'yue'];
        yield ['zh-yue-yue', 'yue-yue'];
        yield ['en-US-abcde', 'abcde'];
    }

    #[DataProvider('unregistered')]
    public function testASubtagThatDoesNotExistIsNamed(string $text, string $subtag): void
    {
        try {
            Tag::parse($text)->validate();
            self::fail('it is valid');
        } catch (TagError $error) {
            self::assertSame($subtag, $error->subtag);
        }
    }

    public function testATagWhoseSubtagsExistIsValid(): void
    {
        foreach (['aaa', 'zxx', 'zh-yue', 'i-klingon', 'x-whatever', 'en-Latn-US-1996-u-ca-x-a', 'es-419'] as $valid) {
            Tag::parse($valid)->validate();
        }
        self::assertSame('zh-yue', (string) Tag::parse('zh-yue'));
    }

    public function testALanguageOfTwoOrThreeLettersHasUpToThreeExtendedLanguages(): void
    {
        self::assertSame('bbb', Tag::parse('aaa-bbb')->extlang());
        self::assertSame('aaa-bbb-ccc', Tag::parse('zh-aaa-bbb-ccc')->extlang());
        self::assertSame(
            [Fault::Malformed, 'ddd', '"ddd" cannot be where it is in a language tag'],
            self::refused('zh-aaa-bbb-ccc-ddd'),
        );
        $after = self::refused('abcd-efg');
        self::assertSame([Fault::Malformed, 'efg', '"efg" cannot be where it is in a language tag'], $after);
        self::assertSame([Fault::Malformed, '', '"" cannot be where it is in a language tag'], self::refused('nl-'));
    }

    public function testAVariantThatBecomesAnotherIsThereOnce(): void
    {
        self::assertSame('ja-alalc97', (string) Tag::parse('ja-alalc97-heploc')->canonical());
        self::assertSame('ja-alalc97', (string) Tag::parse('ja-heploc-alalc97')->canonical());
        self::assertSame('en-a-bb-b-cc-x-dd', (string) Tag::parse('en-b-cc-a-bb-x-dd')->canonical());
    }

    public function testACanonicalFormTooLongToReadLeavesTheTagAsItIs(): void
    {
        $long = 'en-heploc-x' . str_repeat('-a', 56) . '-aaaa';
        self::assertSame(128, \strlen($long));
        self::assertSame('en-alalc97-x-a', (string) Tag::parse('en-heploc-x-a')->canonical());
        self::assertSame($long, (string) Tag::parse($long)->canonical());
    }

    public function testARangeIsWrittenAsItIsAskedFor(): void
    {
        self::assertSame('nl-BE', (string) Range::of(Tag::parse('nl-be')));
        self::assertSame('*-CH', (string) Range::parse('*-ch'));
        self::assertSame('de-DE', (string) Range::parse('de-*-de'));
        self::assertSame([Fault::TooLong, null], self::rangeRefused(str_repeat('a', 129)));
        self::assertSame([Fault::TooLong, null], self::rangeRefused(str_repeat("\xFF", 129)));
        self::assertSame([Fault::NotUtf8, null], self::rangeRefused(str_repeat("\xFF", 128)));
        self::assertSame([Fault::NotUtf8, null], self::rangeRefused("de-\xC3"));
        self::assertSame([Fault::Malformed, 'é'], self::rangeRefused('é'));
        self::assertSame([Fault::Malformed, ''], self::rangeRefused('de--DE'));
        self::assertSame([Fault::Malformed, 'aaaaaaaaa'], self::rangeRefused('de-aaaaaaaaa'));
        self::assertSame([Fault::Malformed, '1'], self::rangeRefused('1'));
        self::assertSame([Fault::Malformed, "DE\n"], self::rangeRefused("de-DE\n"));
        self::assertSame('de-aaaaaaaa', (string) Range::parse('de-aaaaaaaa'));
    }

    public function testARangeMatchesItsTagAndWhatIsMoreSpecific(): void
    {
        $matches = static fn(string $range, string $tag): bool => Range::parse($range)->matches(Tag::parse($tag));
        self::assertTrue($matches('de-DE', 'de-Latn-DE'));
        self::assertTrue($matches('de-DE', 'de-DE-1996'));
        self::assertFalse($matches('de-DE', 'de'));
        self::assertFalse($matches('de-DE', 'de-x-DE'), 'a singleton ends the search');
        self::assertFalse($matches('de', 'en'));
        self::assertTrue($matches('*', 'en'));
        self::assertFalse($matches('*-DE', 'en-US'));
    }

    public function testTheBestTagIsTheFirstChoiceOrWhatIsLeftOfIt(): void
    {
        $tags = static fn(string ...$texts): array => array_values(array_map(Tag::parse(...), $texts));
        $ranges = static fn(string ...$texts): array => array_values(array_map(Range::parse(...), $texts));
        self::assertSame('nl', (string) Languages::lookup($ranges('nl-BE', 'en'), $tags('en', 'nl', 'nl-NL')));
        self::assertNull(Languages::lookup($ranges('*'), $tags('en')));
        self::assertNull(Languages::lookup([], $tags('en')));
        self::assertSame(['nl-BE-x-a', 'nl-BE', 'nl'], Languages::shortened('nl-BE-x-a'));
        self::assertSame(['ab-cd-ef', 'ab-cd', 'ab'], Languages::shortened('ab-cd-ef'));
        self::assertSame(['a-b-c'], Languages::shortened('a-b-c'));
        self::assertSame(['x-a'], Languages::shortened('x-a'));
        self::assertSame(['-', ''], Languages::shortened('-'));
        self::assertSame(
            ["\xFF-b-cd", "\xFF"],
            Languages::shortened("\xFF-b-cd"),
            'bytes that are no text, the same way',
        );
        self::assertSame(['nl', 'en'], array_map(strval(...), Languages::fallbacks($tags('nl', 'en', 'nl'))));
        self::assertContainsOnlyInstancesOf(Tag::class, Languages::fallbacks($tags('nl-BE')));
        $available = $tags('en', 'nl-BE', 'nl');
        self::assertSame([$available[1], $available[2]], Languages::filter($ranges('nl'), $available), 'the very tags');
        self::assertSame($available[2], Languages::lookup($ranges('nl-NL'), $available));
        $left = static fn(string $tag): array => array_map(strval(...), Languages::fallbacks([Tag::parse($tag)]));
        self::assertSame(['i-klingon'], $left('i-klingon'), 'what is left of a tag is a tag');
        self::assertSame(['zh-min-nan', 'zh-min', 'zh'], $left('zh-min-nan'));
        self::assertSame(['x-a-bc-d', 'x-a-bc'], $left('x-a-bc-d'));
        self::assertSame(['en-a-bb-c-dd-x-e-ff', 'en-a-bb-c-dd', 'en-a-bb', 'en'], $left('en-a-bb-c-dd-x-e-ff'));
    }

    public function testAHeaderIsReadWithoutEverBeingRefused(): void
    {
        $accept = AcceptLanguage::read("nl-BE;q=0.5, en;Q=1., fr;q=0, *;q=0, de\t;q=0.25 ");
        self::assertSame(['en', 'nl-BE', 'de'], array_map(strval(...), $accept->ranges()));
        self::assertSame(['fr'], array_map(strval(...), $accept->refused()));
        self::assertContainsOnlyInstancesOf(Range::class, [...$accept->ranges(), ...$accept->refused()]);
        self::assertSame('en', (string) $accept->lookup([Tag::parse('fr'), Tag::parse('en')]));
        self::assertNull(AcceptLanguage::read('fr;q=0, fr-CA')->lookup([Tag::parse('fr')]));
        $french = [Tag::parse('fr'), Tag::parse('fr-CA')];
        self::assertSame('fr-CA', (string) AcceptLanguage::read('fr;q=0, fr-CA')->lookup($french));
        self::assertSame('fr', (string) AcceptLanguage::read('fr, fr-CA;q=0')->lookup(array_reverse($french)));
        $order = static fn(string $header): array => array_map(strval(...), AcceptLanguage::read($header)->ranges());
        self::assertSame(['a', 'b'], $order('a;q=1, b'));
        self::assertSame(['a', 'b'], $order('a, b;q=1'));
        self::assertSame(['a', 'b'], $order('a;q=0.5, b;q=0.125'));
        self::assertSame(['b', 'a'], $order('a;q=0.999, b'));
        self::assertSame(['a'], $order('a;q=1.000, b;q=0.'));
        self::assertSame([], $order('a;q=1.5'));
        self::assertSame([], $order('a;xq=1'), 'a weight is the whole parameter');
        self::assertSame([], $order("a;q=1\n"), 'a weight is the whole parameter');
        self::assertSame(
            ['nl', 'en'],
            $order("nl, \xFF\xFE, en;q=0.5, \xC3(, e\xFF"),
            'bytes that are no text are passed over',
        );
        self::assertSame(
            '',
            (string) AcceptLanguage::read('de-DE-1996, de, *-DE;q=0')->lookup([Tag::parse('de-DE')]),
            'the longest range is the one most about a tag, however it is spelled',
        );
        self::assertSame(
            'fr',
            (string) AcceptLanguage::read('fr;q=0, fr')->lookup([Tag::parse('fr')]),
            'as long as it is wanted it is not refused',
        );
        $many = AcceptLanguage::read(str_repeat(',', 31) . 'en, nl');
        self::assertSame(['en'], array_map(strval(...), $many->ranges()));
    }

    public function testALanguageIsNamedAndSaysWhichWayItIsWritten(): void
    {
        $tag = Tag::parse('nl-BE');
        self::assertSame(['Flemish', 'Vlaams'], [$tag->englishName(), $tag->ownName()]);
        // The names are read once, by the first test that asks for one, so this one asks for an
        // English name and an own one, and for one that is folded.
        self::assertSame('nl-BE', (string) Tag::named('VLAAMS'));
        self::assertSame('nl-BE', (string) Tag::named('flemish'));
        self::assertSame('nb', (string) Tag::named('NORSK BOKMAL'));
        self::assertSame(Extension::answers('locale'), Tag::named('Dutch')?->native() !== null);
        self::assertSame(Direction::Ltr, $tag->direction());
        self::assertSame(Direction::Rtl, Tag::parse('und-IL')->direction());
        self::assertSame(Direction::Rtl, Tag::parse('qaa-Arab')->direction());
        self::assertSame(
            ['ltr', 'rtl'],
            array_map(static fn(Direction $one): string => $one->value, Direction::cases()),
        );
        self::assertNull(Tag::parse('x-ours')->englishName());
        self::assertNull(Tag::parse('tl')->ownName());
        // Bytes that are not UTF-8 name no language, and are no code.
        self::assertNull(Tag::named("Dutch\xFF"));
        self::assertNull(Tag::named(''));
        self::assertFalse(Languages::isIso6391("\xFF\xFE"));
        self::assertTrue(Languages::isIso6391('NL'));
    }

    /** @return array{Fault, ?string, string} */
    private static function refused(string $text): array
    {
        try {
            Tag::parse($text);
        } catch (TagError $error) {
            return [$error->fault, $error->subtag, $error->getMessage()];
        }
        self::fail('it is read');
    }

    /** @return array{Fault, ?string} */
    private static function rangeRefused(string $text): array
    {
        try {
            Range::parse($text);
        } catch (TagError $error) {
            return [$error->fault, $error->subtag];
        }
        self::fail('it is read');
    }
}
