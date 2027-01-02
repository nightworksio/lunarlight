<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Exception;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\FunctionError;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\MessageFunction;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\MessageFormat\Unreadable;
use Override;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's messageformat classes beyond what the vectors ask: what a message is given, a
 * locale that is no tag, what an application's function is given, what it may answer and what it
 * may not, how a selector is asked, what a function throws, plural rules asked of a number in each
 * form PHP holds one, and refusals that cannot be serialised.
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
        $calls = 0;
        $formatter = new Formatter('en', false, ['own' => static function () use ($thrown, &$calls): never {
            $calls++;

            throw $thrown;
        }]);
        try {
            $formatter->format(Message::parse('{$x :own} {$x :own}'), ['x' => 1]);
            self::fail('nothing was thrown');
        } catch (RuntimeException $caught) {
            self::assertSame($thrown, $caught);
        }
        self::assertSame(1, $calls);
    }

    public function testWhatAMessageFunctionThrowsIsThrownAsItIs(): void
    {
        $thrown = new RuntimeException('the function failed');
        foreach (['format', 'select'] as $failing) {
            $function = new readonly class ($thrown, $failing) implements MessageFunction {
                public function __construct(private RuntimeException $thrown, private string $failing)
                {
                }

                #[Override]
                public function format(array $call): array
                {
                    if ($this->failing === 'format') {
                        throw $this->thrown;
                    }

                    return ['value' => 'x', 'text' => 'x', 'selects' => true];
                }

                #[Override]
                public function select(array $value, array $keys, string $locale): never
                {
                    throw $this->thrown;
                }
            };
            try {
                self::selected($function);
                self::fail("nothing was thrown from {$failing}");
            } catch (RuntimeException $caught) {
                self::assertSame($thrown, $caught);
            }
        }
    }

    public function testAFunctionThatFailsSaysWhy(): void
    {
        $formatter = new Formatter('en', false, [
            'own' => static fn(): never => throw new FunctionError('bad_option'),
        ]);
        $formatted = $formatter->format(Message::parse('{$x :own} {$x :none}'), ['x' => 1]);
        self::assertSame('{$x} {$x}', (string) $formatted);
        self::assertSame(['bad_option', 'unknown_function'], array_column($formatted->errors(), 'kind'));
        $refused = new FunctionError('bad_operand');
        self::assertSame('bad_operand', $refused->reason);
        self::assertSame('bad_operand', $refused->getMessage());
        self::assertThrows(
            ValueError::class,
            'syntax_error is no kind of error a function gives',
            static fn(): FunctionError => new FunctionError('syntax_error'),
        );
        self::assertThrows(
            ArgumentCountError::class,
            null,
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): FunctionError => new FunctionError(),
        );
        self::assertThrows(
            TypeError::class,
            "the kind of a function's error is a string",
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): FunctionError => new FunctionError(7),
        );
    }

    public function testASyntaxThereIsNotIsRefused(): void
    {
        self::assertThrows(
            ValueError::class,
            'mf3 is no syntax; it is mf1 or mf2',
            static fn(): Message => Message::parse('hi', 'mf3'),
        );
    }

    public function testAFunctionWithNoOperandIsGivenNone(): void
    {
        $calls = [];
        $formatter = new Formatter('en', false, [
            'own' => static function (array $call) use (&$calls): string {
                $calls[] = $call;

                return 'v';
            },
        ]);
        self::assertSame('v', (string) $formatter->format(Message::parse('{:own}')));
        self::assertCount(1, $calls);
        self::assertIsArray($calls[0]);
        self::assertArrayHasKey('operand', $calls[0]);
        self::assertNull($calls[0]['operand']);
    }

    public function testAFunctionIsAMessageFunctionOrACallable(): void
    {
        foreach (['no function is named so', new stdClass(), 1] as $function) {
            self::assertThrows(
                TypeError::class,
                'a function is a MessageFunction or a callable',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Formatter => new Formatter('en', null, ['own' => $function]),
            );
        }
    }

    public function testAFunctionIsGivenItsOperandAndOptionsEachAsAValueAndItsOptions(): void
    {
        $calls = [];
        $formatter = new Formatter('en', false, [
            'own' => static function (array $call) use (&$calls): array {
                $calls[] = $call;

                return ['value' => 'v', 'text' => 'v', 'options' => ['k' => ['value' => new Number('1.0')]]];
            },
            'next' => static function (array $call) use (&$calls): string {
                $calls[] = $call;

                return 'w';
            },
        ]);
        $message = Message::parse('.local $a = {$x :own k=$y j=|w|} {{{$a :next}}}');
        self::assertSame('w', (string) $formatter->format($message, ['x' => 1, 'y' => 'z']));
        [$own, $next] = $calls;
        self::assertIsArray($own);
        self::assertSame('en', $own['locale']);
        $operand = self::input($own['operand'])['value'];
        self::assertInstanceOf(Number::class, $operand);
        self::assertSame('1', (string) $operand);
        self::assertSame(
            ['j' => ['value' => 'w', 'options' => []], 'k' => ['value' => 'z', 'options' => []]],
            $own['options'],
        );
        self::assertSame(['k'], $own['variable']);
        self::assertIsArray($next);
        $resolved = self::input($next['operand']);
        self::assertSame('v', $resolved['value']);
        $option = self::input($resolved['options']['k'] ?? null)['value'];
        self::assertInstanceOf(Number::class, $option);
        self::assertSame('1.0', (string) $option);
    }

    /**
     * `input`, which is a value as a function is given it.
     *
     * @return array{value: mixed, options: array<mixed>}
     */
    private static function input(mixed $input): array
    {
        self::assertIsArray($input);
        self::assertArrayHasKey('value', $input);
        $options = $input['options'] ?? null;
        self::assertIsArray($options);

        return ['value' => $input['value'], 'options' => $options];
    }

    public function testWhatAFunctionResolvesToIsWrittenWithItsDirectionAndErrors(): void
    {
        foreach (['ltr', 'rtl', null] as $direction) {
            self::assertSame('one', self::called(['value' => 1, 'text' => 'one', 'direction' => $direction]));
        }
        self::assertSame('one', self::called('one'));
        self::assertSame('one', self::called([
            'value' => 1,
            'text' => 'one',
            'options' => ['style' => ['value' => 'long', 'options' => ['a' => ['value' => ['b']]]]],
        ]));
        self::assertSame('{$x}', self::called(['value' => 1, 'text' => ['error' => 'unsupported_operation']]));
        $formatter = new Formatter('en', false, ['own' => static fn(): array => [
            'value' => 1,
            'text' => 'one',
            'errors' => ['bad_option'],
        ]]);
        $formatted = $formatter->format(Message::parse('{$x :own}'), ['x' => 1]);
        self::assertSame('one', (string) $formatted);
        self::assertSame(['bad_option'], array_column($formatted->errors(), 'kind'));
    }

    public function testWhatNoFunctionAnswersIsRefused(): void
    {
        $unwritten = 'a function resolves to a text or the error that stops it';
        $noOption = 'an option is a value and its options';
        $selects = 'whether a value selects is true or false';
        $noOptions = 'the options are an array of values';
        $noList = 'a list of strings was expected';
        foreach ([
            [42, TypeError::class, 'a function answers text or what it resolved to'],
            [null, TypeError::class, 'a function answers text or what it resolved to'],
            [['value' => 1], TypeError::class, $unwritten],
            [['text' => 'one'], TypeError::class, 'a function resolves to a value'],
            [['value' => 1, 'text' => 1], TypeError::class, $unwritten],
            [['value' => 1, 'text' => ['error' => 'bad_option', 'more' => 1]], TypeError::class, $unwritten],
            [
                ['value' => 1, 'text' => ['error' => 'nonsense']],
                ValueError::class,
                'nonsense is no kind of error a function gives',
            ],
            [['value' => 1, 'text' => 'one', 'options' => 'x'], TypeError::class, $noOptions],
            [['value' => 1, 'text' => 'one', 'options' => ['style' => 'long']], TypeError::class, $noOption],
            [['value' => 1, 'text' => 'one', 'options' => ['style' => ['options' => []]]], TypeError::class, $noOption],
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
            [
                ['value' => 1, 'text' => 'one', 'errors' => 'bad_option'],
                TypeError::class,
                'a list of strings was expected',
            ],
            [
                ['value' => true, 'text' => 'one', 'direction' => 'up'],
                ValueError::class,
                'up is no direction; it is ltr or rtl',
            ],
            [
                ['value' => true, 'text' => 'one'],
                TypeError::class,
                'a value of a message is an int, a float, a string, a Number or a list of strings',
            ],
            [['value' => 1, 'text' => 'one', 'direction' => 5], TypeError::class, 'a direction is ltr or rtl'],
            [['value' => 1, 'text' => 'one', 'selects' => 1], TypeError::class, $selects],
            [['value' => 1, 'text' => 'one', 'selects' => null], TypeError::class, $selects],
            [['value' => 1, 'text' => 'one', 'options' => null], TypeError::class, $noOptions],
            [['value' => 1, 'text' => 'one', 'errors' => null], TypeError::class, 'a list of strings was expected'],
            [['value' => 1, 'text' => null], TypeError::class, $unwritten],
            [['value' => 1, 'text' => 'one', 'errors' => ['kind' => 'bad_option']], TypeError::class, $noList],
            [
                ['value' => 1, 'text' => 'one', 'colour' => 'red'],
                TypeError::class,
                'colour is no field of what a function resolved to',
            ],
            [
                ['value' => 1, 'text' => 'one', 'options' => ['style' => ['value' => 'x', 'colour' => 'red']]],
                TypeError::class,
                'colour is no field of an option',
            ],
            [
                ['value' => 1, 'text' => 'one', 'options' => ['style' => ['value' => 'x', 'options' => null]]],
                TypeError::class,
                $noOptions,
            ],
        ] as [$answer, $class, $message]) {
            self::assertThrows($class, $message, static fn(): string => self::called($answer));
        }
        self::assertSame('one', self::called(['value' => 1, 'text' => 'one', 'direction' => null]));
        // An array of integer keys is a list, read in its order, as what `array_filter` leaves is.
        $gapped = ['value' => [3 => 'b', 1 => 'a'], 'text' => 'one', 'errors' => [2 => 'bad_option']];
        $handed = [];
        $formatter = new Formatter('en', false, [
            'own' => static fn(): array => $gapped,
            'list' => static function (array $call) use (&$handed): string {
                $handed = self::input($call['operand'])['value'];

                return 'listed';
            },
        ]);
        $formatted = $formatter->format(Message::parse(".local \$x = {\$y :own}\n{{{\$x :list}}}"), ['y' => 1]);
        self::assertSame('listed', (string) $formatted);
        self::assertSame(['b', 'a'], $handed);
        self::assertSame(['bad_option'], array_column($formatted->errors(), 'kind'));
    }

    public function testAFunctionThatSelectsIsAskedOfWithTheKeysOfItsVariants(): void
    {
        $gender = new class implements MessageFunction {
            /** @var list<array{array<string, mixed>, list<string>, string}> each value, its keys and its locale */
            public array $asked = [];

            #[Override]
            public function format(array $call): array
            {
                return ['value' => $call['operand']['value'] ?? '', 'text' => 'x', 'selects' => true];
            }

            #[Override]
            public function select(array $value, array $keys, string $locale): array
            {
                $this->asked[] = [$value, $keys, $locale];

                return $value['value'] === 'f' ? ['matches' => ['f', 'x'], 'bad' => ['é']] : ['matches' => ['x', 'f']];
            }
        };
        $formatter = new Formatter('en', false, ['shop:gender' => $gender]);
        $message = Message::parse(
            ".local \$g = {\$who :shop:gender}\n.match \$g\nf {{f}}\nx {{x}}\né {{é}}\n* {{other}}",
        );
        $chosen = $formatter->format($message, ['who' => 'f']);
        self::assertSame('f', (string) $chosen);
        self::assertSame(['bad_variant_key'], array_column($chosen->errors(), 'kind'));
        self::assertSame([[['value' => 'f', 'options' => []], ['f', 'x', 'é'], 'en']], $gender->asked);
        self::assertSame('x', (string) $formatter->format($message, ['who' => 'm']));
    }

    public function testWhatNoSelectorAnswersIsRefused(): void
    {
        $unselected = 'a function selects with the keys it matches and those it finds bad';
        foreach ([
            [[], $unselected],
            [['bad' => []], $unselected],
            [['matches' => [1]], 'a list of strings was expected'],
            [['matches' => [], 'bad' => 'x'], 'a list of strings was expected'],
            [['matches' => [], 'bad' => null], 'a list of strings was expected'],
            [['matches' => null], 'a list of strings was expected'],
            [['matches' => [], 'colour' => 1], 'colour is no field of a selection'],
        ] as [$answer, $message]) {
            $selector = new readonly class ($answer) implements MessageFunction {
                public function __construct(private mixed $answer)
                {
                }

                #[Override]
                public function format(array $call): array
                {
                    return ['value' => 'x', 'text' => 'x', 'selects' => true];
                }

                #[Override]
                public function select(array $value, array $keys, string $locale): array
                {
                    // @phpstan-ignore return.type (answered wrong on purpose, to be refused)
                    return $this->answer;
                }
            };
            self::assertThrows(TypeError::class, $message, static fn(): string => self::selected($selector));
        }
        self::assertThrows(
            TypeError::class,
            'a function that selects is a MessageFunction',
            static fn(): string => self::selected(
                static fn(): array => ['value' => 'x', 'text' => 'x', 'selects' => true],
            ),
        );
        $failing = new class implements MessageFunction {
            #[Override]
            public function format(array $call): array
            {
                return ['value' => 'x', 'text' => 'x', 'selects' => true];
            }

            #[Override]
            public function select(array $value, array $keys, string $locale): never
            {
                throw new FunctionError('bad_selector');
            }
        };
        self::assertSame('other', self::selected($failing));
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
        $formatter = new Formatter('en', false, ['own' => static fn(): mixed => $answer]);

        return (string) $formatter->format(Message::parse('{$x :own}'), ['x' => 1]);
    }

    /** What a message chosen by `own`, which is `function`, is written as. */
    private static function selected(MessageFunction|Closure $function): string
    {
        $formatter = new Formatter('en', false, ['own' => $function]);
        $message = ".local \$x = {x :own}\n.match \$x\nx {{x}}\n* {{other}}";

        return (string) $formatter->format(Message::parse($message));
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
