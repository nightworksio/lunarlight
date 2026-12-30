<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\FunctionError;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\MessageFunction;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\MessageFormat\PseudoRefused;
use Lunarlight\MessageFormat\Samples;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\MessageFormat\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use stdClass;
use TypeError;
use ValueError;

/**
 * Every vector under `vectors/messageformat/`, answered by the extension's classes as the
 * crate's own runner answers it. What `input` and `expect` hold is in that directory's
 * README; a message that is written is asked only what its `expect` has.
 */
final class MessageFormatVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'messageformat';

    /** What the vector being answered expects, which says what is asked of a message. */
    private mixed $expected = null;

    /**
     * As every runner answers a vector, but read here: the conformance suite holds the
     * noncharacter the shared reader takes for U+0000, and no key of these vectors
     * begins with U+0000, for which that reader stands it in. A `<>` in them is no seam, which
     * only the vectors of a component that holds credentials have.
     */
    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $vector = json_decode(
            Files::read($path),
            flags: JSON_THROW_ON_ERROR | JSON_BIGINT_AS_STRING,
        );
        self::assertInstanceOf(stdClass::class, $vector);
        $this->expected = $vector->expect;
        $input = Input::of($path, $vector->input);

        self::assertSame(Vector::json($vector->expect), Vector::json($this->answer($input)));
        self::assertSame([], $input->unread(), 'the runner does not know how to read all of it');
    }

    protected function answer(Input $input): array
    {
        $syntax = $input->maybe('syntax') ?? 'mf2';
        $read = static fn(string $text): Message => Message::parse($text, $syntax);
        if ($input->has('parse')) {
            return ['ok' => self::texts($input->texts('parse'), static function (string $text) use ($syntax): mixed {
                try {
                    Message::parse($text, $syntax);

                    return true;
                } catch (Unreadable $error) {
                    return self::errors($error->errors);
                }
            })];
        }
        if ($input->has('arguments')) {
            return ['ok' => self::texts(
                $input->texts('arguments'),
                static fn(string $text): object => (object) array_map(
                    static fn(array $argument): array => [$argument['kinds'], $argument['start'], $argument['end']],
                    $read($text)->arguments(),
                ),
            )];
        }
        if ($input->has('pseudo')) {
            return ['ok' => array_map(
                static fn(Input $group): object => self::pseudo($group, $syntax),
                $input->objects('pseudo'),
            )];
        }
        if ($input->has('pseudo_laravel')) {
            return ['ok' => array_map(
                static fn(Input $group): object => self::pseudo($group, 'laravel'),
                $input->objects('pseudo_laravel'),
            )];
        }
        if ($input->has('pseudo_keeping')) {
            return ['ok' => array_map(
                static fn(Input $group): object => self::keeping($group, null),
                $input->objects('pseudo_keeping'),
            )];
        }
        if ($input->has('pseudo_write_keeping')) {
            return ['ok' => array_map(
                static fn(Input $group): object => self::keeping($group, $syntax),
                $input->objects('pseudo_write_keeping'),
            )];
        }
        if ($input->has('pseudo_laravel_keeping')) {
            return ['ok' => array_map(
                static fn(Input $group): object => self::keeping($group, 'laravel'),
                $input->objects('pseudo_laravel_keeping'),
            )];
        }
        if ($input->has('check')) {
            return ['ok' => self::each(
                $input->any('check'),
                static fn(string $locale, array $messages): object => self::texts(
                    $messages,
                    static fn(string $text): array => self::findings($read($text)->check($locale)),
                ),
            )];
        }
        if ($input->has('compare')) {
            return ['ok' => self::each(
                $input->any('compare'),
                static fn(string $source, array $messages): object => self::texts(
                    $messages,
                    static fn(string $text): array => self::findings($read($text)->compare($read($source))),
                ),
            )];
        }
        foreach (['cardinal', 'ordinal'] as $kind) {
            if ($input->has($kind)) {
                return ['ok' => self::each(
                    $input->any($kind),
                    static function (string $locale, array $numbers) use ($kind): object {
                        $rules = $kind === 'cardinal' ? PluralRules::cardinal($locale) : PluralRules::ordinal($locale);

                        return self::texts($numbers, $rules->category(...));
                    },
                )];
            }
        }
        if ($input->has('plural_samples')) {
            // The extension answers each category's samples in the shape the vectors write them.
            return ['ok' => self::each(
                $input->any('plural_samples'),
                static fn(string $kind, array $locales): object => self::texts(
                    $locales,
                    static fn(string $locale): object => self::samples($kind === 'cardinal'
                        ? PluralRules::cardinal($locale)
                        : PluralRules::ordinal($locale)),
                ),
            )];
        }
        $read = static function (string $text, bool $header): PluralForms|array|null {
            try {
                return $header ? PluralForms::fromHeader($text) : PluralForms::parse($text);
            } catch (Unreadable $error) {
                return self::errors($error->errors)[0];
            }
        };
        foreach (['plural_forms' => false, 'plural_header' => true] as $asked => $header) {
            if ($input->has($asked)) {
                return ['ok' => self::texts(
                    $input->texts($asked),
                    static function (string $text) use ($read, $header): mixed {
                        $forms = $read($text, $header);
                        if (!$forms instanceof PluralForms) {
                            return $forms;
                        }
                        self::assertSame(
                            (string) $forms,
                            (string) PluralForms::parse((string) $forms),
                            'it reads back as the same',
                        );

                        return (string) $forms;
                    },
                )];
            }
        }
        if ($input->has('plural_evaluate')) {
            return ['ok' => self::each(
                $input->any('plural_evaluate'),
                static function (string $value, array $counts): object {
                    $forms = PluralForms::parse($value);

                    return self::texts($counts, static function (string $count) use ($forms): array|string {
                        try {
                            return [$forms->evaluate($count), $forms->form($count)];
                        } catch (Unevaluable $none) {
                            return [$none->reason, $forms->form($count)];
                        } catch (ValueError $refused) {
                            return $refused->getMessage();
                        }
                    });
                },
            )];
        }
        if ($input->has('plural_categories')) {
            return ['ok' => self::each(
                $input->any('plural_categories'),
                static fn(string $locale, array $values): object => self::texts(
                    $values,
                    static function (string $value) use ($locale): array {
                        $forms = PluralForms::parse($value);
                        $mapping = $forms->categories($locale);
                        self::assertCount($forms->nplurals(), $mapping['forms']);
                        self::assertSame($mapping['findings'] === [], $mapping['agrees']);

                        return [
                            'forms' => $mapping['forms'],
                            'names' => $mapping['names'],
                            'findings' => array_map(self::finding(...), $mapping['findings']),
                        ];
                    },
                ),
            )];
        }
        $expected = $this->expected instanceof stdClass ? $this->expected->ok : [];
        self::assertIsArray($expected);
        $asked = $input->objects('format');
        self::assertCount(\count($expected), $asked);

        $answers = [];
        foreach ($asked as $at => $message) {
            $answer = $expected[$at] ?? null;
            self::assertInstanceOf(stdClass::class, $answer);
            $answers[] = self::written($message, $syntax, $answer);
        }

        return ['ok' => $answers];
    }

    /** The options of a group: a preset by its name, or all four. */
    private static function made(Input $options): Pseudo
    {
        return $options->has('preset')
            ? Pseudo::preset($options->text('preset'))
            : new Pseudo(
                $options->any('accents') === true,
                $options->number('share'),
                $options->text('open'),
                $options->text('close'),
            );
    }

    /**
     * Each message of a group as its options write it, or why it is not written: the kind, and for a
     * message that cannot be read its first error.
     */
    private static function pseudo(Input $group, string $syntax): object
    {
        $options = $group->object('options');
        $texts = $group->texts('messages');
        try {
            $pseudo = self::made($options);
        } catch (PseudoRefused $refused) {
            return self::texts($texts, static fn(): array => [$refused->reason]);
        }

        return self::texts($texts, static function (string $text) use ($pseudo, $syntax): mixed {
            try {
                return $syntax === 'laravel' ? $pseudo->laravel($text) : $pseudo->write($text, $syntax);
            } catch (PseudoRefused $refused) {
                return [$refused->reason];
            } catch (Unreadable $unread) {
                return self::errors($unread->errors)[0] ?? [];
            }
        });
    }

    /**
     * Each text of a group as its options write it around the ranges under it, or why it is not
     * written: a text of no syntax where `syntax` is null, and otherwise a message of it or of Laravel.
     */
    private static function keeping(Input $group, ?string $syntax): object
    {
        $options = $group->object('options');

        $kept = static function (string $text, array $keep) use ($options, $syntax): mixed {
            $ranges = [];
            foreach ($keep as $range) {
                self::assertIsArray($range);
                $start = $range[0] ?? null;
                $end = $range[1] ?? null;
                self::assertIsInt($start);
                self::assertIsInt($end);
                $ranges[] = [$start, $end];
            }
            try {
                $pseudo = self::made($options);

                return match ($syntax) {
                    null => $pseudo->keeping($text, $ranges),
                    'laravel' => $pseudo->laravelKeeping($text, $ranges),
                    default => $pseudo->writeKeeping($text, $ranges, $syntax),
                };
            } catch (PseudoRefused $refused) {
                return [$refused->reason];
            } catch (Unreadable $unread) {
                return self::errors($unread->errors)[0] ?? [];
            }
        };

        return self::each($group->any('messages'), $kept);
    }

    /** What is asked of a message that is written: all that `expected` has. */
    private static function written(Input $asked, string $syntax, stdClass $expected): object
    {
        $asked->maybe('needs');
        $isolate = $asked->any('isolate');
        $formatter = new Formatter(
            $asked->maybe('locale') ?? 'en',
            \is_bool($isolate) ? $isolate : null,
            [
                'test:function' => self::tested(true, true),
                'test:format' => self::tested(true, false),
                'test:select' => self::tested(false, true),
                'test:locale' => self::localed(),
                'test:answer' => self::answering(
                    self::held($asked->any('answer')),
                    self::held($asked->any('selection')),
                ),
            ],
        );
        $arguments = [];
        foreach ((array) ($asked->any('arguments') ?? []) as $name => $value) {
            $arguments[(string) $name] = $value;
        }
        $text = $asked->text('message');
        $refused = null;
        try {
            $formatted = $formatter->format(Message::parse($text, $syntax), $arguments);
            [$written, $parts, $errors] = [(string) $formatted, $formatted->parts(), $formatted->errors()];
        } catch (Unreadable $error) {
            [$written, $parts, $errors] = ['', [], $error->errors];
            self::assertIsArray($errors);
        } catch (TypeError|ValueError $error) {
            if (!self::misanswered($error)) {
                throw $error;
            }
            [$written, $parts, $errors, $refused] = ['', [], [], 'request'];
        }
        $kinds = array_column($errors, 'kind');
        $answers = [];
        foreach ((array) $expected as $question => $answer) {
            $answers[$question] = match ($question) {
                'text' => $written,
                'parts' => array_map(
                    static fn(mixed $part): mixed => \is_array($part) ? (object) $part : $part,
                    $parts,
                ),
                'errors' => self::errors($errors),
                'refused' => $refused,
                'an_error' => array_filter(
                    $kinds,
                    static fn(mixed $kind): bool => \in_array($kind, (array) $answer, true),
                ) !== [] ? $answer : $kinds,
                default => self::fail("{$question} is nothing to ask"),
            };
        }

        return (object) $answers;
    }

    /**
     * The functions of the conformance suite, which are in the README: `test:function` writes and
     * selects, `test:format` only writes, and `test:select` only selects.
     */
    private static function tested(bool $writes, bool $selects): MessageFunction
    {
        return new readonly class ($writes, $selects) implements MessageFunction {
            public function __construct(private bool $writes, private bool $selects)
            {
            }

            /**
             * @param array{
             *     operand: ?array{
             *         value: mixed,
             *         options: array<string, array{value: mixed, options: array<string, mixed>}>,
             *     },
             *     options: array<string, array{value: mixed, options: array<string, mixed>}>,
             * } $call
             *
             * @return array{
             *     value: Number,
             *     options: array<string, array{value: mixed, options: array<string, mixed>}>,
             *     text: string|array{error: string},
             *     selects: bool,
             *     errors: list<string>,
             * }
             */
            #[Override]
            public function format(array $call): array
            {
                $operand = $call['operand'] ?? throw new FunctionError('bad_operand');
                $number = self::number($operand['value']);
                $options = $call['options'] + $operand['options'];
                $written = (string) $number;
                [$whole, $fraction] = str_contains($written, '.') ? explode('.', $written, 2) : [$written, '0'];
                $text = match (self::option($options, 'decimalPlaces')) {
                    '', '0' => $whole,
                    '1' => "{$whole}." . $fraction[0],
                    default => throw new FunctionError('bad_option'),
                };
                $fails = self::option($options, 'fails');
                $errors = \in_array($fails, ['', 'never', 'select', 'format', 'always'], true) ? [] : ['bad_option'];
                $writes = $this->writes && !\in_array($fails, ['format', 'always'], true);

                return [
                    'value' => $number,
                    'options' => $options,
                    'text' => $writes ? $text : ['error' => 'bad_option'],
                    'selects' => $this->selects,
                    'errors' => $errors,
                ];
            }

            /**
             * @param array{
             *     value: mixed,
             *     options: array<string, array{value: mixed, options: array<string, mixed>}>,
             * } $value
             * @param list<string> $keys
             *
             * @return array{matches: list<string>, bad: list<string>}
             */
            #[Override]
            public function select(array $value, array $keys, string $locale): array
            {
                if (\in_array(self::option($value['options'], 'fails'), ['select', 'always'], true)) {
                    throw new FunctionError('bad_selector');
                }
                $number = (string) self::number($value['value']);
                $best = self::option($value['options'], 'decimalPlaces') === '1' ? ['1.0', '1'] : ['1'];
                $bad = array_filter($keys, static function (string $key): bool {
                    try {
                        new Number($key);

                        return false;
                    } catch (ValueError) {
                        return true;
                    }
                });

                return [
                    'matches' => $number === '1' ? array_values(array_intersect($best, $keys)) : [],
                    'bad' => array_values($bad),
                ];
            }

            /** The number a value is, where it is one or text that is one. */
            private static function number(mixed $value): Number
            {
                try {
                    return $value instanceof Number ? $value : new Number(\is_string($value) ? $value : '');
                } catch (ValueError) {
                    throw new FunctionError('bad_operand');
                }
            }

            /**
             * The text of an option: empty where it is not there, and `[]` where it is a list, which is
             * none of the values an option of theirs takes.
             *
             * @param array<string, array{value: mixed, options: array<string, mixed>}> $options
             */
            private static function option(array $options, string $name): string
            {
                $value = $options[$name]['value'] ?? '';

                return match (true) {
                    \is_array($value) => '[]',
                    \is_string($value), $value instanceof Number => (string) $value,
                    default => '',
                };
            }
        };
    }

    /**
     * `:test:locale`, which selects by the locale it is given: it writes the text or number it is
     * given as it is, and matches the key that is the locale.
     */
    private static function localed(): MessageFunction
    {
        return new readonly class implements MessageFunction {
            /** @param array{operand: ?array{value: mixed}} $call */
            #[Override]
            public function format(array $call): array
            {
                $value = $call['operand']['value'] ?? null;
                if (!\is_string($value) && !$value instanceof Number) {
                    throw new FunctionError('bad_operand');
                }

                return ['value' => $value, 'text' => (string) $value, 'selects' => true];
            }

            /**
             * @param list<string> $keys
             *
             * @return array{matches: list<string>}
             */
            #[Override]
            public function select(array $value, array $keys, string $locale): array
            {
                return ['matches' => \in_array($locale, $keys, true) ? [$locale] : []];
            }
        };
    }

    /**
     * Whether `error` is the extension's refusal of an answer of a function's in no shape an answer
     * has, which the bridge refuses as a `request`. A refusal said otherwise, such as of a number
     * no message is given, is of another kind, and fails the vector.
     */
    private static function misanswered(TypeError|ValueError $error): bool
    {
        $said = [
            'a function answers text or what it resolved to',
            'a function resolves to a value',
            'a function resolves to a text or the error that stops it',
            'the options are an array of values',
            'an option is a value and its options',
            'a direction is ltr or rtl',
            'whether a value selects is true or false',
            'a list of strings was expected',
            'a function selects with the keys it matches and those it finds bad',
            'a value of a message is an int, a float, a string, a Number or a list of strings',
        ];
        $patterns = [
            '/^.+ is no field of (what a function resolved to|an option|a selection)$/',
            '/^.+ is no kind of error a function gives$/',
            '/^.+ is no direction; it is ltr or rtl$/',
        ];
        $message = $error->getMessage();

        return \in_array($message, $said, true)
            || array_filter($patterns, static fn(string $pattern): bool => preg_match($pattern, $message) === 1) !== [];
    }

    /** What a vector holds, as PHP's own values: an object of it is an array. */
    private static function held(mixed $held): mixed
    {
        return json_decode(json_encode($held, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * `:test:answer`, which answers what the message holds as it is: its `answer` when it is asked
     * to format, and its `selection` when it is asked to select.
     */
    private static function answering(mixed $answer, mixed $selection): MessageFunction
    {
        return new readonly class ($answer, $selection) implements MessageFunction {
            public function __construct(private mixed $answer, private mixed $selection)
            {
            }

            #[Override]
            public function format(array $call): mixed
            {
                // @phpstan-ignore return.type (answered as the vector holds it, to be read or refused)
                return $this->answer;
            }

            #[Override]
            public function select(array $value, array $keys, string $locale): array
            {
                // @phpstan-ignore return.type (answered as the vector holds it, to be read or refused)
                return $this->selection;
            }
        };
    }

    /** What `answer` gives for each entry of an object, under its name. */
    private static function each(mixed $asked, Closure $answer): object
    {
        self::assertInstanceOf(stdClass::class, $asked);
        $answers = [];
        foreach ((array) $asked as $name => $value) {
            self::assertIsArray($value);
            $answers[(string) $name] = $answer((string) $name, $value);
        }

        return (object) $answers;
    }

    /**
     * What `answer` gives for each of the texts, under the text.
     *
     * @param array<mixed> $texts
     */
    private static function texts(array $texts, Closure $answer): object
    {
        $answers = [];
        foreach ($texts as $text) {
            self::assertIsString($text);
            $answers[$text] = $answer($text);
        }

        return (object) $answers;
    }

    /**
     * The samples of each of `rules`' categories, each an array of them checked as it is read:
     * a wrong answer for every locale is a diff of thousands of lines, which PHPUnit takes
     * longer to write than a run for each mutant is given, and such a run is to fail, not stop.
     */
    private static function samples(PluralRules $rules): object
    {
        $samples = $rules->samples();
        self::assertContainsOnlyInstancesOf(Samples::class, $samples);

        return (object) array_map(
            static fn(Samples $of): array => [
                'integers' => array_map(strval(...), $of->integers),
                'more_integers' => $of->moreIntegers,
                'decimals' => array_map(strval(...), $of->decimals),
                'more_decimals' => $of->moreDecimals,
            ],
            $samples,
        );
    }

    /**
     * Each error as a vector writes it: its kind, the line it starts on, where it starts and where it ends.
     *
     * @return list<list<mixed>>
     */
    private static function errors(mixed $errors): array
    {
        self::assertIsList($errors);

        return array_map(static function (mixed $error): array {
            self::assertIsArray($error);

            return [$error['kind'] ?? null, $error['line'] ?? null, $error['start'] ?? null, $error['end'] ?? null];
        }, $errors);
    }

    /**
     * A finding about a `Plural-Forms` as a vector writes it: its kind, then what it is about.
     *
     * @param array<string, mixed> $finding
     *
     * @return list<mixed>
     */
    private static function finding(array $finding): array
    {
        return match ($finding['kind']) {
            'unevaluable' => ['unevaluable', $finding['count'], $finding['error']],
            'out_of_range' => ['out_of_range', $finding['count'], $finding['value']],
            'unused_form' => ['unused_form', $finding['form']],
            'shared_form' => ['shared_form', $finding['form'], $finding['categories']],
            'split_category' => ['split_category', $finding['category'], $finding['forms']],
            default => self::fail('that is no finding this runner knows'),
        };
    }

    /**
     * @param list<array{kind: string, name: string, start: int, end: int, meant: ?string}> $findings
     *
     * @return list<list<mixed>>
     */
    private static function findings(array $findings): array
    {
        return array_map(
            static fn(array $finding): array => [
                $finding['kind'],
                $finding['name'],
                $finding['start'],
                $finding['end'],
                ...($finding['meant'] === null ? [] : [$finding['meant']]),
            ],
            $findings,
        );
    }
}
