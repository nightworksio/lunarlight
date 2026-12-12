<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Exception;
use Lunarlight\Native\MessageFormat\Formatter;
use Lunarlight\Native\MessageFormat\Message;
use Lunarlight\Native\MessageFormat\Number;
use Lunarlight\Native\MessageFormat\PluralForms;
use Lunarlight\Native\MessageFormat\PluralRules;
use Lunarlight\Native\MessageFormat\Unevaluable;
use Lunarlight\Native\MessageFormat\Unreadable;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's messageformat classes beyond what the vectors ask: what a message is given, a
 * locale that is no tag, what an application's function may answer and what it may not, what it
 * throws, plural rules asked of a number in each form PHP holds one, and refusals that cannot be
 * serialised.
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
        self::assertThrows(
            TypeError::class,
            'a list of strings was expected',
            static fn(): mixed => $formatter->format($message, ['x' => ['a', 1]]),
        );
        self::assertThrows(
            ValueError::class,
            'inf is not a number a message is given',
            static fn(): mixed => $formatter->format($message, ['x' => INF]),
        );
    }

    public function testALocaleThatIsNoTagIsRefused(): void
    {
        foreach ([
            static fn(): Formatter => new Formatter('no tag', false),
            static fn(): array => Message::parse('hi')->check('no tag'),
            static fn(): PluralRules => PluralRules::cardinal('no tag'),
            static fn(): PluralRules => PluralRules::ordinal('no tag'),
        ] as $refused) {
            self::assertThrows(ValueError::class, '"no tag" cannot be where it is in a language tag', $refused);
        }
    }

    public function testWhatAFunctionThrowsIsThrownAsItIs(): void
    {
        $thrown = new RuntimeException('the function failed');
        $formatter = new Formatter('en', false, static fn(): never => throw $thrown);
        try {
            $formatter->format(Message::parse('{$x :own}'), ['x' => 1]);
            self::fail('nothing was thrown');
        } catch (RuntimeException $caught) {
            self::assertSame($thrown, $caught);
        }
    }

    public function testFunctionsThatCannotBeCalledAreRefused(): void
    {
        self::assertThrows(
            TypeError::class,
            'the functions are a callable',
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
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
            [['text' => 'one'], TypeError::class, 'a function resolves to a value'],
            [['value' => 1, 'text' => 'one', 'options' => ['style' => 1]], TypeError::class, 'an option is text'],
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
        self::assertThrows(ValueError::class, 'one is not a number', static fn(): string => $rules->category('one'));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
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

    public function testARefusalCannotBeSerialised(): void
    {
        foreach ([
            static fn(): mixed => Message::parse('{'),
            static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
        ] as $refused) {
            try {
                $refused();
                self::fail('it was taken');
            } catch (Unreadable|Unevaluable $refusal) {
                try {
                    serialize($refusal);
                    self::fail($refusal::class . ' was serialised');
                } catch (Exception $said) {
                    $refusedAs = 'Serialization of \'' . $refusal::class . '\' is not allowed';
                    self::assertSame($refusedAs, $said->getMessage());
                }
            }
        }
    }
}
