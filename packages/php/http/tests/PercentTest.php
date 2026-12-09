<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Percent;
use Lunarlight\Http\PercentError;
use Lunarlight\Http\PercentKind;
use PHPUnit\Framework\TestCase;

final class PercentTest extends TestCase
{
    public function testTheUnreservedCharactersAreKeptAndEveryOtherByteEscapedInCapitals(): void
    {
        self::assertSame('aZ09-._~', Percent::encode('aZ09-._~'));
        self::assertSame('a%20b%2Fc%3Fd%23e%25f%2Bg', Percent::encode('a b/c?d#e%f+g'));
        self::assertSame('%C3%A9', Percent::encode('é'));
        self::assertSame('%00%7F%FF', Percent::encode("\x00\x7F\xFF"));
        self::assertSame('', Percent::encode(''));
    }

    public function testASetKeepsWhatItIsToldToButNeverAPercentOrAByteBeyondAscii(): void
    {
        self::assertSame('a/b:c%20d', Percent::encode('a/b:c d', '/:'));
        self::assertSame('100%25', Percent::encode('100%', '%'));
        self::assertSame('%C3%A9', Percent::encode('é', 'é'));
        self::assertSame('$%26', Percent::encode('$&', "\x24"));
        self::assertSame('aZ09*-._%7E%20%2F', Percent::encode('aZ09*-._~ /', '', Percent::FORM));
        self::assertSame('%25%34%31%20%C3%A9', Percent::encode('%41 é', '', 'A%é'));
        self::assertSame('a*%7E/', Percent::encode('a*~/', '/', Percent::FORM));
        self::assertSame('a+b%2Bc*%7E', Percent::form('a b+c*~'));
        self::assertSame(['++', '', '%C3%A9'], [Percent::form('  '), Percent::form(''), Percent::form('é')]);
    }

    public function testTheLenientDecoderReadsAnEscapeInEitherCaseAndAnythingElseAsItself(): void
    {
        self::assertSame('a/b/c', Percent::decode('a%2Fb%2fc'));
        self::assertSame("\xFF", Percent::decode('%FF'));
        self::assertSame('100%', Percent::decode('100%'));
        self::assertSame('%zz%4g', Percent::decode('%zz%4g'));
        self::assertSame('%A', Percent::decode('%%41'));
        self::assertSame('%41', Percent::decode('%2541'));
        self::assertSame('a+b', Percent::decode('a+b'));
    }

    public function testTheStrictDecoderReadsWholeTextAndRefusesTheRestWhereItStands(): void
    {
        self::assertSame('café', Percent::decodeText('caf%C3%A9'));
        self::assertSame('café', Percent::decodeText('café'));
        foreach ([['100%', 3, PercentKind::Escape], ['%4g', 0, PercentKind::Escape],
            ['%FF', 0, PercentKind::Text], ['a%C3%28', 1, PercentKind::Text],
            ['%41%E2%82', 3, PercentKind::Text], ['é%ED%A0%80', 2, PercentKind::Text],
            ["\n%FF", 1, PercentKind::Text], ['a%41b%42%FF', 8, PercentKind::Text]] as [$text, $at, $kind]) {
            try {
                Percent::decodeText($text);
                self::fail("{$text} was decoded");
            } catch (PercentError $refused) {
                self::assertSame([$kind, $kind->value, $at], [$refused->reason, $refused->kind, $refused->at]);
            }
        }
    }

    public function testALongTextIsRefusedWhereItGoesWrongInLittleMemory(): void
    {
        memory_reset_peak_usage();
        $before = memory_get_usage();
        try {
            Percent::decodeText(str_repeat('a', 1_000_000) . '%41%FF');
            self::fail('the text was decoded');
        } catch (PercentError $refused) {
            self::assertSame(1_000_003, $refused->at);
        }
        self::assertLessThan(16_000_000, memory_get_peak_usage() - $before);
    }

    public function testAnErrorSaysWhereAndNeverWhat(): void
    {
        try {
            Percent::decodeText('token=s3cr3t%');
            self::fail('the text was decoded');
        } catch (PercentError $refused) {
            self::assertSame('a `%` is not followed by two hexadecimal digits, at byte 12', $refused->getMessage());
        }
        $this->expectExceptionMessage('what the text decodes to is not UTF-8, at byte 0');
        Percent::decodeText('%FF');
    }
}
