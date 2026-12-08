<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class SpellingTest extends TestCase
{
    public function testEverySpellingHasANameInTheOrderTheyAreAnsweredIn(): void
    {
        self::assertSame(
            [
                'written', 'url', 'form', 'form_spaced', 'json', 'base64', 'base64_unpadded', 'base64url',
                'base64url_unpadded',
            ],
            array_map(static fn(Spelling $spelling): string => $spelling->value, Spelling::cases()),
        );
        self::assertSame(
            ['a b~*', 'a%20b~%2A', 'a+b%7E*', 'a%20b%7E*', 'a b~*', 'YSBifio=', 'YSBifio', 'YSBifio=', 'YSBifio'],
            array_map(static fn(Spelling $spelling): string => $spelling->of('a b~*'), Spelling::cases()),
        );
        self::assertSame(
            '\u001f\b\f\"' . "\u{1F600}\u{2028}/\x7F",
            Spelling::Json->of("\x1F\x08\f\"\u{1F600}\u{2028}/\x7F"),
        );
        self::assertSame('77-_77-_Pg==', Spelling::Base64Url->of("\u{FFFF}\u{FFFF}>"));
    }

    public function testEachSpellingCarriesTheNameOfTheSecret(): void
    {
        $named = array_map(
            static fn(Secret $secret): ?string => $secret->name,
            Spelling::spellings(Secret::named('TOKEN', 'a b')),
        );
        self::assertSame(['TOKEN', 'TOKEN', 'TOKEN', 'TOKEN'], $named);
        self::assertSame('123', Spelling::spellings(Secret::of('123'))[0]->expose());
    }

    public function testABlankValueIsWhiteSpaceAloneAndATextThatIsNoUtf8IsNone(): void
    {
        self::assertTrue(Spelling::blank("\u{3000} \t"));
        self::assertFalse(Spelling::blank("\xFF"));
        self::assertSame([], Spelling::spellingsInEitherCase(Secret::of("\u{2028}")));
    }

    /** The extension spells text. Bytes that are none are spelled all the same. */
    public function testAValueThatIsNotTextIsSpelledAllTheSame(): void
    {
        self::assertSame(
            ["\xFF ", '%FF%20', '%FF+', '/yA=', '/yA', '_yA=', '_yA'],
            array_map(
                static fn(Secret $secret): string => $secret->expose(),
                Spelling::spellings(Secret::named('KEY', "\xFF ")),
            ),
        );
        self::assertSame(
            ["\xFFa", "\xFFA", '%FFa', '%ffa', '%FFA', '/2E=', '/2e=', '/2E', '/2e', '_2E=', '_2e=', '_2E', '_2e'],
            array_map(
                static fn(Secret $secret): string => $secret->expose(),
                Spelling::spellingsInEitherCase(Secret::of("\xFFa")),
            ),
        );
        self::assertSame('%FF', Spelling::Url->of("\xFF"));
        self::assertSame("\xFF\\u0001", Spelling::Json->of("\xFF\x01"));
    }
}
