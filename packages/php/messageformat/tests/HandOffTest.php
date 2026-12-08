<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\Bytes\Extension;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use PHPUnit\Framework\TestCase;

/**
 * A message is answered the same whichever engine reads and writes it, and what one engine made
 * the other takes: the extension is only faster.
 */
final class HandOffTest extends TestCase
{
    private const array MODES = [
        'ceil', 'floor', 'expand', 'trunc', 'halfCeil', 'halfFloor', 'halfExpand', 'halfTrunc', 'halfEven',
    ];

    private const array NUMBERS = [
        '0', '-0', '0.007', '0.07', '0.1', '0.125', '0.25', '0.375', '1.1', '1.125', '1.2', '1.23', '1.25', '1.3',
        '1.35', '1.375', '1.4', '1.45', '1.5', '1.6', '1.625', '1.75', '1.8', '1.875', '1.95', '1.99', '2.5', '9.8',
        '9.99', '-1.25', '-1.375', '-1.6', '-9.99', '1234.5678', '0.0005', '-0.0005', '99.875',
    ];

    public function testEitherEngineRoundsANumberAlike(): void
    {
        $rounding = [];
        foreach (['1', '2', '5', '25', '50', '250', '10'] as $increment) {
            foreach (self::MODES as $mode) {
                foreach ([0, 1, 2, 3] as $digits) {
                    $rounding[] = "{\$x :number useGrouping=never roundingIncrement={$increment}"
                        . " maximumFractionDigits={$digits} roundingMode={$mode}}";
                }
            }
        }
        $message = Message::parse(implode(' ', $rounding));
        $written = static fn(Formatter $formatter): array => array_map(
            static fn(string $number): string => (string) $formatter->format($message, ['x' => Number::of($number)]),
            self::NUMBERS,
        );
        self::assertSame(
            $written(new Formatter('en', false)),
            Extension::without(static fn(): array => $written(new Formatter('en', false))),
        );
    }

    public function testEitherEngineWritesTheDigitsAlike(): void
    {
        $options = [
            'minimumIntegerDigits=3', 'minimumFractionDigits=2', 'maximumSignificantDigits=2',
            'minimumSignificantDigits=4',
            'maximumSignificantDigits=2 maximumFractionDigits=3 roundingPriority=morePrecision',
            'maximumSignificantDigits=2 maximumFractionDigits=3 roundingPriority=lessPrecision',
            'trailingZeroDisplay=stripIfInteger minimumFractionDigits=2', 'signDisplay=always',
            'signDisplay=exceptZero', 'signDisplay=negative', 'signDisplay=never',
        ];
        $message = Message::parse(implode(' ', array_map(
            static fn(string $option): string => "{\$x :number useGrouping=never {$option}}",
            $options,
        )) . ' {$x :integer useGrouping=never} {$x :offset useGrouping=never subtract=3}');
        $written = static fn(Formatter $formatter): array => array_map(
            static fn(string $number): string => (string) $formatter->format($message, ['x' => Number::of($number)]),
            self::NUMBERS,
        );
        self::assertSame(
            $written(new Formatter('en', false)),
            Extension::without(static fn(): array => $written(new Formatter('en', false))),
        );
    }

    public function testEachEngineTakesWhatTheOtherMade(): void
    {
        $native = Message::parse('{$n :number} {$t}');
        $own = Extension::without(static fn(): Message => Message::parse('{$n :number} {$t}'));
        $arguments = ['n' => Number::of('1.5'), 't' => 'x'];
        $ownNumber = Extension::without(static fn(): Number => Number::of('2.5'));
        $formatter = new Formatter('en', false);
        $ownFormatter = Extension::without(static fn(): Formatter => new Formatter('en', false));
        self::assertSame('1.5 x', (string) $formatter->format($own, $arguments));
        self::assertSame('1.5 x', (string) $ownFormatter->format($native, $arguments));
        self::assertSame('2.5 x', (string) $formatter->format($native, ['n' => $ownNumber, 't' => 'x']));
        self::assertSame([], $native->compare($own));
        self::assertSame([], $own->compare($native));
    }

    public function testEitherEngineAnswersPluralsAlike(): void
    {
        $answers = static function (): array {
            $forms = PluralForms::parse(
                'nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2;',
            );

            return [
                PluralRules::cardinal('pl')->categories(),
                PluralRules::ordinal('cy')->categories(),
                array_map(PluralRules::cardinal('fr')->category(...), [0, 1, 1.5, 2, '1000000', '1e6', '1.0']),
                $forms->categories('pl'),
                $forms->categories('en'),
                array_map($forms->evaluate(...), ['0', '1', '22', '112', '18446744073709551615']),
                (string) $forms,
                (string) PluralForms::fromHeader("Plural-Forms: nplurals=2; plural=(n==1) ? 0 : 1;\n"),
            ];
        };
        self::assertSame($answers(), Extension::without($answers));
    }
}
