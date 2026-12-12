<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Native\MessageFormat\Formatter;
use Lunarlight\Native\MessageFormat\Message;
use Lunarlight\Native\MessageFormat\Number;
use Lunarlight\Native\MessageFormat\PluralRules;
use PHPUnit\Framework\TestCase;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's messageformat classes beyond what the vectors ask: what a message is given, what
 * an application's function may answer and what it may not, and plural rules asked of a number in
 * each form PHP holds one.
 */
final class MessageFormatClassesTest extends TestCase
{
    public function testAValueNoMessageIsGivenIsRefused(): void
    {
        $formatter = new Formatter('en', false);
        $message = Message::parse('{$x}');
        self::assertSame('1 2.5 a 7', implode(' ', array_map(
            static fn(mixed $value): string => (string) $formatter->format($message, ['x' => $value]),
            [1, 2.5, 'a', new Number('7')],
        )));
        foreach ([true, new stdClass()] as $value) {
            self::assertThrows(
                TypeError::class,
                'a value of a message is an int, a float, a string, a Number or a list of strings',
                static fn(): mixed => $formatter->format($message, ['x' => $value]),
            );
        }
    }

    public function testFunctionsThatCannotBeCalledAreRefused(): void
    {
        self::assertThrows(
            TypeError::class,
            'the functions are a callable',
            static fn(): Formatter => new Formatter('en', null, 'no function is named so'),
        );
    }

    public function testASyntaxThereIsNotIsRefused(): void
    {
        self::assertThrows(ValueError::class, null, static fn(): Message => Message::parse('hi', 'mf3'));
    }

    public function testWhatAFunctionResolvesToIsWrittenWithItsDirectionAndErrors(): void
    {
        foreach (['ltr', 'rtl', null] as $direction) {
            self::assertSame('one', self::called(['value' => 1, 'text' => 'one', 'direction' => $direction]));
        }
        self::assertSame('one', self::called(['value' => 1, 'text' => 'one', 'options' => ['style' => 'long']]));
        $formatter = new Formatter('en', false, static fn(): array => [
            'value' => 1,
            'text' => 'one',
            'errors' => ['bad_option'],
        ]);
        $formatted = $formatter->format(Message::parse('{$x :own}'), ['x' => 1]);
        self::assertSame('one', (string) $formatted);
        self::assertSame(['bad_option'], array_column($formatted->errors(), 'kind'));
    }

    public function testWhatNoFunctionAnswersIsRefused(): void
    {
        foreach ([
            [42, TypeError::class, 'a function answers null, an error or what it resolved to'],
            ['nonsense', ValueError::class, 'nonsense is no kind of error a function gives'],
            [['value' => 1], TypeError::class, 'a function resolves to a text or a text_error'],
            [
                ['value' => 1, 'text' => 'one', 'direction' => 'up'],
                ValueError::class,
                'up is no direction; it is ltr or rtl',
            ],
            [
                ['value' => 1, 'text' => 'one', 'errors' => ['nonsense']],
                ValueError::class,
                'nonsense is no kind of error a function gives',
            ],
        ] as [$answer, $class, $message]) {
            self::assertThrows($class, $message, static fn(): string => self::called($answer));
        }
    }

    public function testAPluralCategoryIsOfANumberInEachFormPhpHoldsOne(): void
    {
        $rules = PluralRules::cardinal('en');
        foreach ([1, '1', new Number('1')] as $one) {
            self::assertSame('one', $rules->category($one));
        }
        self::assertSame('other', $rules->category(2.5));
        self::assertThrows(TypeError::class, 'a number was expected', static fn(): string => $rules->category(['1']));
    }

    public function testEachCategoryIsNamedWithItsRuleInTheOrderCldrWritesThem(): void
    {
        foreach ([
            [PluralRules::cardinal('en'), ['one', 'other']],
            [PluralRules::cardinal('fr'), ['one', 'many', 'other']],
            [PluralRules::ordinal('en'), ['one', 'two', 'few', 'other']],
        ] as [$rules, $names]) {
            $categories = $rules->categories();
            self::assertSame($names, array_keys($categories));
            foreach ($categories as $rule) {
                self::assertNotSame('', $rule);
            }
        }
    }

    /** What `{$x :own}` is written as, where the function `own` answers `answer`. */
    private static function called(mixed $answer): string
    {
        $formatter = new Formatter('en', false, static fn(): mixed => $answer);

        return (string) $formatter->format(Message::parse('{$x :own}'), ['x' => 1]);
    }

    /**
     * That `call` throws a `class`, with `message` where it is given.
     *
     * @param class-string<Throwable> $class
     */
    private static function assertThrows(string $class, ?string $message, callable $call): void
    {
        try {
            $call();
            self::fail("{$class} was not thrown");
        } catch (Throwable $thrown) {
            self::assertInstanceOf($class, $thrown, $thrown->getMessage());
            if ($message !== null) {
                self::assertSame($message, $thrown->getMessage());
            }
        }
    }
}
