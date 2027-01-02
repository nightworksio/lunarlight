<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Sample;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\MessageFormat\Unreadable;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * What each of the extension's messageformat classes answers, held to the value: a number as it is
 * written, a message written, each category's samples, gettext's forms and counts, and what each
 * refusal holds, each with a value no default holds, so that a method that answered anything else
 * would be told apart.
 */
final class MessageFormatAnswersTest extends TestCase
{
    public function testTheBoundsAreTheCratesOwn(): void
    {
        $tables = Tables::of('messageformat');
        $bounds = [
            'MESSAGE_MOST_BYTES' => [Message::class, 'MOST_BYTES'],
            'MESSAGE_MOST_DEPTH' => [Message::class, 'MOST_DEPTH'],
            'FORMATTER_MOST_BYTES' => [Formatter::class, 'MOST_BYTES'],
            'FORMATTER_MOST_CALLS' => [Formatter::class, 'MOST_CALLS'],
            'PLURAL_FORMS_MOST_BYTES' => [PluralForms::class, 'MOST_BYTES'],
            'PLURAL_FORMS_MOST_NODES' => [PluralForms::class, 'MOST_NODES'],
            'PLURAL_FORMS_MOST_DEPTH' => [PluralForms::class, 'MOST_DEPTH'],
            'PLURAL_FORMS_MOST_FORMS' => [PluralForms::class, 'MOST_FORMS'],
            'PLURAL_FORMS_EVALUATED_DEPTH' => [PluralForms::class, 'EVALUATED_DEPTH'],
        ];
        foreach ($bounds as $name => [$class, $constant]) {
            self::assertArrayHasKey($name, $tables);
            self::assertSame($tables[$name], new ReflectionClassConstant($class, $constant)->getValue(), $name);
        }
    }

    public function testANumberIsWrittenAsItWasGiven(): void
    {
        self::assertSame(['1.50', '-20000000'], [(string) Number::of('1.50'), (string) new Number('-2e7')]);
    }

    public function testAMessageIsWrittenWithItsArguments(): void
    {
        $formatted = new Formatter('en', false)->format(Message::parse('Hello {$name}, {$count} left'), [
            'name' => 'Ada',
            'count' => 42,
        ]);

        self::assertSame(['Hello Ada, 42 left', []], [(string) $formatted, $formatted->errors()]);
    }

    public function testEachCategorySaysItsSamplesAsCldrWritesThem(): void
    {
        $samples = PluralRules::cardinal('ru-UA')->samples();
        $few = $samples['few'];
        $other = $samples['other'];

        self::assertSame(['one', 'few', 'many', 'other'], array_keys($samples));
        self::assertSame('few', PluralRules::cardinal('ru-UA')->category(23));
        self::assertSame(
            [['2~4', '22~24', '32~34', '42~44', '52~54', '62', '102', '1002'], true, [], false],
            [array_map(strval(...), $few->integers), $few->moreIntegers, $few->decimals, $few->moreDecimals],
        );
        self::assertSame(
            [[], false, '0.0~1.5', true],
            [$other->integers, $other->moreIntegers, (string) $other->decimals[0], $other->moreDecimals],
        );
        self::assertSame(
            [['2', '4'], ['62', '62']],
            array_map(static fn(Sample $sample): array => [$sample->first, $sample->last], [
                $few->integers[0],
                $few->integers[5],
            ]),
        );
    }

    public function testGettextsFormsSayHowManyAndWhichACountTakes(): void
    {
        $forms = PluralForms::parse('nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n != 0 ? 1 : 2;');

        self::assertSame(
            [3, '2', 2, 1],
            [$forms->nplurals(), $forms->evaluate('0'), $forms->form('0'), $forms->form('5')],
        );
    }

    public function testARefusalHoldsWhatWasWrong(): void
    {
        try {
            Message::parse('Hello {$name');
            self::fail('it was read');
        } catch (Unreadable $refused) {
            self::assertSame([['kind' => 'syntax_error', 'line' => 1, 'start' => 12, 'end' => 12]], $refused->errors);
            $said = $refused->said();
            self::assertSame(['lines.on_line', 1], [$said['id'] ?? null, $said['arguments']['line'] ?? null]);
            self::assertContains('messageformat.kind.syntax_error', Said::ids($said));
        }
        try {
            Message::parse("Hello\n{\$name");
            self::fail('it was read');
        } catch (Unreadable $refused) {
            self::assertSame([['kind' => 'syntax_error', 'line' => 2, 'start' => 12, 'end' => 12]], $refused->errors);
            self::assertStringStartsWith('line 2: ', $refused->getMessage());
        }
        try {
            PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('7');
            self::fail('it was evaluated');
        } catch (Unevaluable $refused) {
            self::assertSame(['division_by_zero', 'the expression divides by zero'], [
                $refused->reason,
                $refused->getMessage(),
            ]);
            self::assertContains('messageformat.evaluation.division_by_zero', Said::ids($refused->said()));
        }
    }
}
