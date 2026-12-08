<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\MessageFormat\Number;
use PHPUnit\Framework\TestCase;
use ValueError;

/** A number keeps how it was written on its way through PHP. */
final class NumberTest extends TestCase
{
    public function testANumberIsWrittenAsItWasGiven(): void
    {
        self::assertSame(['1.0', '-1.50', '1000', '0.0012', '0'], [
            (string) Number::of('1.0'),
            (string) Number::of('-1.50'),
            (string) Number::of('1e3'),
            (string) Number::of('1.2E-3'),
            (string) Number::of('0'),
        ]);
        self::assertSame('1.0', (string) Number::of('1.0')->own());
    }

    public function testWhatIsNoNumberIsRefused(): void
    {
        foreach ([
            '01' => '01',
            '.5' => '.5',
            '+1' => '+1',
            '' => '',
            "1\xFF" => "1\u{FFFD}",
            '1e400' => '1e400',
        ] as $text => $said) {
            try {
                Number::of($text);
                self::fail("{$said} was taken");
            } catch (ValueError $error) {
                self::assertSame("{$said} is not a number", $error->getMessage());
            }
        }
    }
}
