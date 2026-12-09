<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Closure;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Sample;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\MessageFormat\Unreadable;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/** What the vectors do not ask of plural rules and gettext's forms: the values PHP gives them, and their refusals. */
final class PluralTest extends TestCase
{
    public function testANumberIsWhatPhpGives(): void
    {
        $rules = PluralRules::cardinal('en');
        self::assertSame(['one', 'other', 'other', 'other', 'other'], [
            $rules->category(1),
            $rules->category(1.5),
            $rules->category('1.0'),
            $rules->category(Number::of('1.0')),
            $rules->category(0),
        ]);
        self::assertSame(['one', 'two', 'few', 'other'], [
            PluralRules::ordinal('en')->category(21),
            PluralRules::ordinal('en')->category('22'),
            PluralRules::ordinal('en')->category(23.0),
            PluralRules::ordinal('en')->category(Number::of('24')),
        ]);
    }

    public function testTheCategoriesHaveTheirFirstNumbers(): void
    {
        self::assertSame(['one' => '1', 'other' => '0'], PluralRules::cardinal('en')->categories());
        self::assertSame(
            ['one' => '1', 'two' => '2', 'few' => '3', 'other' => '0'],
            PluralRules::ordinal('en')->categories(),
        );
        self::assertSame(['other' => '0'], PluralRules::cardinal('tlh')->categories());
        self::assertSame(['other' => '0'], PluralRules::cardinal('ja')->categories());
    }

    public function testEachCategoryHasCldrsSamples(): void
    {
        $russian = PluralRules::cardinal('ru')->samples();
        self::assertSame(['one', 'few', 'many', 'other'], array_keys($russian));
        self::assertSame(['1', '21', '31', '41', '51', '61', '71', '81'], self::written($russian['one']->integers));
        self::assertTrue($russian['one']->moreIntegers);
        self::assertSame([], $russian['one']->decimals);
        self::assertFalse($russian['one']->moreDecimals);
        self::assertSame('2', $russian['few']->integers[0]->first);
        self::assertSame('4', $russian['few']->integers[0]->last);
        self::assertSame([], $russian['other']->integers);
        $many = PluralRules::cardinal('fr')->samples()['many'];
        self::assertSame(['1000000'], self::written($many->integers));
        self::assertTrue($many->moreIntegers);
        self::assertSame([], $many->decimals);
        self::assertTrue($many->moreDecimals);
        self::assertSame(['other'], array_keys(PluralRules::ordinal('xx')->samples()));
    }

    public function testWhatIsNoNumberIsRefused(): void
    {
        $rules = PluralRules::cardinal('en');
        self::assertSame(
            '01 is not a number',
            self::thrown(static fn(): string => $rules->category('01'), ValueError::class)->getMessage(),
        );
        self::assertSame(
            'inf is not a number a message is given',
            self::thrown(static fn(): string => $rules->category(INF), ValueError::class)->getMessage(),
        );
        self::thrown(static fn(): string => $rules->category("\xFF"), TypeError::class);
        self::thrown(static fn(): PluralRules => PluralRules::cardinal(''), ValueError::class);
        self::thrown(static fn(): PluralRules => PluralRules::ordinal('-'), ValueError::class);
    }

    public function testFormsAreReadAndWrittenBack(): void
    {
        $forms = PluralForms::parse('nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n != 0 ? 1 : 2;');
        self::assertSame(3, $forms->nplurals());
        self::assertSame('nplurals=3; plural=n % 10 == 1 && n % 100 != 11 ? 0 : n != 0 ? 1 : 2;', (string) $forms);
        self::assertSame(['0', '1', '2'], [$forms->evaluate('21'), $forms->evaluate('5'), $forms->evaluate('0')]);
        self::assertSame([0, 1, 2], [$forms->form('21'), $forms->form('5'), $forms->form('0')]);
        self::assertSame([
            'agrees' => false,
            'findings' => [['form' => 2, 'kind' => 'unused_form']],
            'forms' => [['one'], ['other'], []],
            'names' => ['one', 'other', null],
        ], PluralForms::parse('nplurals=3; plural=n != 1;')->categories('en'));
        self::thrown(static fn(): array => $forms->categories(''), ValueError::class);
    }

    public function testACountIsSixtyFourBitsInDecimal(): void
    {
        $forms = PluralForms::parse('nplurals=2; plural=n - 1;');
        self::assertSame('18446744073709551615', $forms->evaluate('0'));
        self::assertSame('18446744073709551614', $forms->evaluate('18446744073709551615'));
        self::assertSame(0, $forms->form('0'));
        self::assertSame(1, $forms->form('2'));
        foreach (['', '-1', '1.0', '+1', ' 1', "1\n", '18446744073709551616', "\xFF"] as $count) {
            $refused = self::thrown(static fn(): string => $forms->evaluate($count), ValueError::class);
            self::assertStringEndsWith(
                ' is no count: a count is a whole number from 0 to 18446744073709551615, in decimal',
                $refused->getMessage(),
            );
            self::thrown(static fn(): int => $forms->form($count), ValueError::class);
        }
        self::assertSame(
            '"18446744073709551616" is no count: a count is a whole number from 0 to 18446744073709551615, in decimal',
            self::thrown(
                static fn(): string => $forms->evaluate('18446744073709551616'),
                ValueError::class,
            )->getMessage(),
        );
    }

    public function testAnExpressionWithNoValueSaysWhy(): void
    {
        $divides = PluralForms::parse('nplurals=2; plural=n / (n - 1);');
        $unevaluable = self::thrown(static fn(): string => $divides->evaluate('1'), Unevaluable::class);
        self::assertSame('division_by_zero', $unevaluable->kind);
        self::assertSame(0, $divides->form('1'));
        $remainder = PluralForms::parse('nplurals=2; plural=n % 0;');
        self::assertSame(
            'division_by_zero',
            self::thrown(static fn(): string => $remainder->evaluate('1'), Unevaluable::class)->kind,
        );
        $deep = PluralForms::parse('nplurals=2; plural=' . str_repeat('n + ', 100) . 'n;');
        $tooDeep = self::thrown(static fn(): string => $deep->evaluate('1'), Unevaluable::class);
        self::assertSame('too_deep', $tooDeep->kind);
        self::assertSame('the expression is more than 100 nodes deep', $tooDeep->getMessage());
    }

    public function testFormsThatCannotBeReadAreRefused(): void
    {
        $unreadable = self::thrown(
            static fn(): PluralForms => PluralForms::parse('nplurals=7; plural=n;'),
            Unreadable::class,
        );
        self::assertSame([['end' => 10, 'kind' => 'forms_out_of_range', 'start' => 9]], $unreadable->errors);
        $refused = self::thrown(
            static fn(): PluralForms => PluralForms::parse("nplurals=2; plural=\xFF;"),
            ValueError::class,
        );
        self::assertSame('the plural forms are not UTF-8', $refused->getMessage());
    }

    public function testAHeaderMayHaveNoForms(): void
    {
        self::assertNull(PluralForms::fromHeader("Content-Type: text/plain; charset=UTF-8\n"));
        $forms = PluralForms::fromHeader("Language: fr\nplural-forms: nplurals=2; plural=n > 1;\n");
        self::assertSame('nplurals=2; plural=n > 1;', (string) $forms);
        $twice = "Plural-Forms: nplurals=1; plural=0;\nPlural-Forms: nplurals=1; plural=0;\n";
        self::assertSame(
            'duplicate_field',
            self::thrown(
                static fn(): ?PluralForms => PluralForms::fromHeader($twice),
                Unreadable::class,
            )->errors[0]['kind'],
        );
        self::thrown(static fn(): ?PluralForms => PluralForms::fromHeader("\xFF"), ValueError::class);
    }

    /**
     * @template T of Throwable
     *
     * @param Closure(): mixed $call
     * @param class-string<T> $class
     *
     * @return T
     */
    private static function thrown(Closure $call, string $class): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            self::assertInstanceOf($class, $thrown);

            return $thrown;
        }
        self::fail("no {$class} was thrown");
    }

    /**
     * Samples as CLDR writes them: a number, or a range as `first~last`.
     *
     * @param list<Sample> $samples
     *
     * @return list<string>
     */
    private static function written(array $samples): array
    {
        return array_map(
            static fn(Sample $sample): string => $sample->first === $sample->last
                ? $sample->first
                : "{$sample->first}~{$sample->last}",
            $samples,
        );
    }
}
