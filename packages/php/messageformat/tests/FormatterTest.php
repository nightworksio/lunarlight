<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * What the vectors do not ask of a formatter: the values PHP gives it, the application's functions,
 * and its refusals.
 */
final class FormatterTest extends TestCase
{
    public function testAValueIsWhatPhpGives(): void
    {
        $formatter = new Formatter('en');
        $message = Message::parse('{$a} {$b} {$c}');
        self::assertSame(
            "7 1.5 \u{2068}text\u{2069}",
            (string) $formatter->format($message, ['a' => 7, 'b' => 1.5, 'c' => 'text']),
        );
        $plain = new Formatter('en', false);
        self::assertSame(
            '1 -0 x',
            (string) $plain->format($message, ['a' => Number::of('1.0'), 'b' => -0.0, 'c' => 'x']),
        );
        $list = Message::parse('{$a :icu:list}');
        self::assertSame(
            Formatter::localizes() ? 'a, b, and c' : 'a, b, c',
            (string) $plain->format($list, ['a' => ['a', 'b', 'c']]),
        );
    }

    public function testANameIsInItsOneForm(): void
    {
        $formatter = new Formatter('en', false);
        self::assertSame('both', (string) $formatter->format(Message::parse("{\$e\u{301}}"), ["\u{e9}" => 'both']));
        self::assertSame('{$a}', (string) $formatter->format(Message::parse('{$a}')));
        self::assertSame('zero', (string) $formatter->format(Message::parse('{0}', 'mf1'), [0 => 'zero']));
    }

    public function testIsolationIsAskedOrTheSyntaxs(): void
    {
        $mf2 = Message::parse('{$a}');
        $mf1 = Message::parse('{a}', 'mf1');
        $isolated = "\u{2068}x\u{2069}";
        self::assertSame($isolated, (string) new Formatter('en')->format($mf2, ['a' => 'x']));
        self::assertSame('x', (string) new Formatter('en')->format($mf1, ['a' => 'x']));
        self::assertSame('x', (string) new Formatter('en', false)->format($mf2, ['a' => 'x']));
        self::assertSame($isolated, (string) new Formatter('en', true)->format($mf1, ['a' => 'x']));
    }

    public function testAFormattedMessageHasItsPartsAndErrors(): void
    {
        $formatted = new Formatter('en')->format(Message::parse('Hi {$name} {#b}{$gone}{/b}'), ['name' => 'Ana']);
        self::assertSame("Hi \u{2068}Ana\u{2069} \u{2068}{\$gone}\u{2069}", (string) $formatted);
        self::assertSame([
            'Hi ',
            ['isolate' => "\u{2068}"],
            ['value' => 'Ana'],
            ['isolate' => "\u{2069}"],
            ' ',
            ['open' => 'b'],
            ['isolate' => "\u{2068}"],
            ['fallback' => '$gone'],
            ['isolate' => "\u{2069}"],
            ['close' => 'b'],
        ], $formatted->parts());
        self::assertSame([['end' => 22, 'kind' => 'unresolved_variable', 'start' => 15]], $formatted->errors());
    }

    /** @return iterable<string, array{mixed, class-string<Throwable>, string}> */
    public static function refused(): iterable
    {
        yield 'a bool' => [
            true,
            TypeError::class,
            'a value of a message is an int, a float, a string, a Number or a list of strings',
        ];
        yield 'text that is not UTF-8' => [
            "\xFF",
            TypeError::class,
            'a value of a message is an int, a float, a string, a Number or a list of strings',
        ];
        yield 'a list of other than strings' => [[1], TypeError::class, 'a list of strings was expected'];
        yield 'infinity' => [INF, ValueError::class, 'inf is not a number a message is given'];
        yield 'below infinity' => [-INF, ValueError::class, '-inf is not a number a message is given'];
        yield 'no number' => [NAN, ValueError::class, 'NaN is not a number a message is given'];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('refused')]
    public function testAValueAMessageTakesNotIsRefused(mixed $value, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        new Formatter('en')->format(Message::parse('{$a}'), ['a' => $value]);
    }

    public function testALocaleThatIsNoTagIsRefused(): void
    {
        foreach (['', "\xFF"] as $locale) {
            try {
                new Formatter($locale);
                self::fail('the locale was taken');
            } catch (ValueError $error) {
                self::assertNotSame('', $error->getMessage());
            }
        }
    }

    public function testAFunctionOfTheApplicationsIsCalled(): void
    {
        $asked = [];
        $functions = static function (string $name, array $given) use (&$asked): ?array {
            $asked[] = [$name, $given];
            if ($name !== 'shop:price') {
                return null;
            }
            self::assertIsArray($given['operand']);
            $value = $given['operand']['value'] ?? null;
            self::assertInstanceOf(Number::class, $value);

            return [
                'value' => Number::of("{$value}0"),
                'text' => "EUR {$value}",
                'options' => ['currency' => 'EUR'],
                'chooses' => ['priced'],
                'direction' => 'ltr',
                'errors' => [],
            ];
        };
        $formatter = new Formatter('nl', false, $functions);
        $message = Message::parse(
            ".local \$p = {\$n :number}\n.local \$q = {\$p :shop:price}\n.match \$q\npriced {{{\$q} {\$n "
                . ":shop:none}}}\n* {{none}}",
        );
        $formatted = $formatter->format($message, ['n' => 1.5, 'x' => 'y']);
        self::assertSame('EUR 1.5 {$n}', (string) $formatted);
        self::assertSame([
            ['end' => 95, 'kind' => 'bad_variant_key', 'start' => 64],
            ['end' => 93, 'kind' => 'unknown_function', 'start' => 78],
        ], $formatted->errors());
        self::assertSame(['shop:price', 'shop:none'], array_column($asked, 0));
        self::assertSame('nl', $asked[0][1]['locale']);
        self::assertSame([], $asked[0][1]['options']);
        self::assertSame([], $asked[0][1]['variable']);
        $operand = $asked[0][1]['operand'];
        self::assertIsArray($operand);
        self::assertSame(
            ['value', 'options', 'text', 'text_error', 'chooses', 'direction', 'errors'],
            array_keys($operand),
        );
        self::assertNull($operand['text_error']);
    }

    public function testAMessageCallsTheApplicationsFunctionsAsOftenAsItMayAndNoMore(): void
    {
        $calls = static fn(int $count): string => implode('', array_map(
            static fn(int $at): string => "{{$at} :shop:f}",
            range(0, $count - 1),
        ));
        $most = Formatter::MOST_CALLS;
        $called = 0;
        $counted = static function () use (&$called): array {
            ++$called;

            return ['value' => 'x', 'text' => 'x'];
        };
        $at = (new Formatter('en', false, $counted))->format(Message::parse($calls($most)));
        self::assertSame(str_repeat('x', $most), (string) $at);
        self::assertSame(64, $called);
        $past = (new Formatter('en', false, static fn(): array => ['value' => 'x', 'text' => 'x']))
            ->format(Message::parse($calls($most + 2)));
        self::assertSame(str_repeat('x', $most) . '{|64|}{|65|}', (string) $past);
        self::assertSame(['too_many_calls', 'too_many_calls'], array_column($past->errors(), 'kind'));
        // Without functions each call is counted all the same.
        $none = (new Formatter('en', false))->format(Message::parse($calls($most + 1)));
        $kinds = array_column($none->errors(), 'kind');
        self::assertSame(['unknown_function', 'too_many_calls'], \array_slice($kinds, -2));
    }

    public function testAFunctionIsGivenTheOptionsAVariableSet(): void
    {
        $asked = [];
        $functions = static function (string $name, array $given) use (&$asked): array {
            $asked[] = $given;

            return ['value' => 'v', 'text_error' => 'bad_operand', 'options' => ['b' => 'x', 'a' => 'y']];
        };
        $formatter = new Formatter('en', false, $functions);
        $formatted = $formatter->format(Message::parse('{:a:b k=$v j=|w| i=$v}'), ['v' => 'value']);
        self::assertSame('{:a:b}', (string) $formatted);
        self::assertSame([['end' => 22, 'kind' => 'bad_operand', 'start' => 0]], $formatted->errors());
        self::assertNull($asked[0]['operand']);
        self::assertSame(['i' => 'value', 'j' => 'w', 'k' => 'value'], $asked[0]['options']);
        self::assertSame(['i', 'k'], $asked[0]['variable']);
    }

    public function testAFunctionThatRefusesSaysWhy(): void
    {
        $formatter = new Formatter('en', false, static fn(): string => 'bad_option');
        $formatted = $formatter->format(Message::parse('{x :a:b}'));
        self::assertSame([['end' => 8, 'kind' => 'bad_option', 'start' => 0]], $formatted->errors());
    }

    public function testWhatAFunctionResolvesToIsGivenToTheNext(): void
    {
        $operands = [];
        $functions = static function (string $name, array $given) use (&$operands): array {
            $operands[] = $given['operand'];

            return $name === 'a:first'
                ? [
                    'value' => ['l', 'm'],
                    'text_error' => 'bad_operand',
                    // The keys of a list a function answers are not its own: it is read as a list.
                    'chooses' => ['best' => 'k'],
                    'direction' => 'rtl',
                    'errors' => [3 => 'bad_option'],
                ]
                : ['value' => 2, 'text' => 'two'];
        };
        $formatter = new Formatter('en', false, $functions);
        $formatted = $formatter->format(Message::parse(".local \$a = {x :a:first}\n{{{\$a :a:second}}}"));
        self::assertSame('two', (string) $formatted);
        self::assertSame([
            'value' => ['l', 'm'],
            'options' => [],
            'text' => null,
            'text_error' => 'bad_operand',
            'chooses' => ['k'],
            'direction' => 'rtl',
            'errors' => ['bad_option'],
        ], $operands[1]);
    }

    /** @return iterable<string, array{mixed, class-string<Throwable>, string}> */
    public static function answers(): iterable
    {
        yield 'an int' => [1, TypeError::class, 'a function answers null, an error or what it resolved to'];
        yield 'an error that is not UTF-8' => [
            "\xFF",
            TypeError::class,
            'a function answers null, an error or what it resolved to',
        ];
        yield 'no kind of error' => ['wrong', ValueError::class, 'wrong is no kind of error a function gives'];
        yield 'a syntax error' => [
            'syntax_error',
            ValueError::class,
            'syntax_error is no kind of error a function gives',
        ];
        yield 'too many calls' => [
            'too_many_calls',
            ValueError::class,
            'too_many_calls is no kind of error a function gives',
        ];
        yield 'no value' => [['text' => 'x'], TypeError::class, 'a function resolves to a value'];
        yield 'a value of null' => [
            ['value' => null, 'text' => 'x'],
            TypeError::class,
            'a function resolves to a value',
        ];
        yield 'an option that is no text' => [
            ['value' => 1, 'text' => 'x', 'options' => ['a' => 1]],
            TypeError::class,
            'an option is text',
        ];
        yield 'no text' => [['value' => 1], TypeError::class, 'a function resolves to a text or a text_error'];
        yield 'a text that is no text' => [
            ['value' => 1, 'text' => 1],
            TypeError::class,
            'a function resolves to a text or a text_error',
        ];
        yield 'no kind of text error' => [
            ['value' => 1, 'text_error' => 'wrong'],
            ValueError::class,
            'wrong is no kind of error a function gives',
        ];
        yield 'keys that are no text' => [
            ['value' => 1, 'text' => 'x', 'chooses' => [1]],
            TypeError::class,
            'a list of strings was expected',
        ];
        yield 'no direction' => [
            ['value' => 1, 'text' => 'x', 'direction' => 'up'],
            ValueError::class,
            'up is no direction; it is ltr or rtl',
        ];
        yield 'errors that are no text' => [
            ['value' => 1, 'text' => 'x', 'errors' => [1]],
            TypeError::class,
            'a list of strings was expected',
        ];
        yield 'no kind of errors' => [
            ['value' => 1, 'text' => 'x', 'errors' => ['wrong']],
            ValueError::class,
            'wrong is no kind of error a function gives',
        ];
        yield 'a value a message takes not' => [
            ['value' => true, 'text' => 'x'],
            TypeError::class,
            'a value of a message is an int, a float, a string, a Number or a list of strings',
        ];
        yield 'the value last' => [
            ['value' => true, 'text' => 'x', 'direction' => 'up'],
            ValueError::class,
            'up is no direction; it is ltr or rtl',
        ];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('answers')]
    public function testAnAnswerThatIsNoneIsThrownOnceTheMessageIsWritten(
        mixed $answer,
        string $class,
        string $message,
    ): void {
        $calls = 0;
        $functions = static function () use (&$calls, $answer): mixed {
            ++$calls;

            return $answer;
        };
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        try {
            new Formatter('en', false, $functions)->format(Message::parse('{x :a:b} {y :a:b}'));
        } finally {
            self::assertSame(1, $calls);
        }
    }

    public function testWhatAFunctionThrowsIsThrownOnceTheMessageIsWritten(): void
    {
        $thrown = new RuntimeException('the price list is gone');
        $calls = 0;
        $functions = static function () use (&$calls, $thrown): never {
            ++$calls;

            throw $thrown;
        };
        try {
            new Formatter('en', false, $functions)->format(Message::parse('{x :a:b} {y :a:b}'));
            self::fail('nothing was thrown');
        } catch (RuntimeException $caught) {
            self::assertSame($thrown, $caught);
        }
        self::assertSame(1, $calls);
    }

}
