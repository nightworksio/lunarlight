<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Native\MessageFormat\Formatter;
use Lunarlight\Native\MessageFormat\Message;
use Lunarlight\Native\MessageFormat\Number;
use Lunarlight\Native\MessageFormat\PluralForms;
use Lunarlight\Native\MessageFormat\PluralRules;
use Lunarlight\Native\MessageFormat\Unevaluable;
use Lunarlight\Native\MessageFormat\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use stdClass;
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
                            return [$none->kind, $forms->form($count)];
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

    /** What is asked of a message that is written: all that `expected` has. */
    private static function written(Input $asked, string $syntax, stdClass $expected): object
    {
        $asked->maybe('needs');
        $isolate = $asked->any('isolate');
        $formatter = new Formatter(
            $asked->maybe('locale') ?? 'en',
            \is_bool($isolate) ? $isolate : null,
            self::tested(...),
        );
        $arguments = [];
        foreach ((array) ($asked->any('arguments') ?? []) as $name => $value) {
            $arguments[(string) $name] = $value;
        }
        $text = $asked->text('message');
        try {
            $formatted = $formatter->format(Message::parse($text, $syntax), $arguments);
            [$written, $parts, $errors] = [(string) $formatted, $formatted->parts(), $formatted->errors()];
        } catch (Unreadable $error) {
            [$written, $parts, $errors] = ['', [], $error->errors];
            self::assertIsArray($errors);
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
     * The functions of the conformance suite, which are in the README: `test:function`
     * writes and chooses, `test:format` only writes, and `test:select` only chooses.
     *
     * @param array{operand: ?array{value: mixed, options: array<string, string>}, options: array<string, string>} $call
     *
     * @return array<string, mixed>|string|null
     */
    private static function tested(string $name, array $call): array|string|null
    {
        [$writes, $chooses] = match ($name) {
            'test:function' => [true, true],
            'test:format' => [true, false],
            'test:select' => [false, true],
            default => [null, null],
        };
        if ($writes === null) {
            return null;
        }
        $operand = $call['operand'];
        if ($operand === null) {
            return 'bad_operand';
        }
        $value = $operand['value'];
        try {
            $number = $value instanceof Number ? $value : new Number(\is_string($value) ? $value : '');
        } catch (ValueError) {
            return 'bad_operand';
        }
        $options = $call['options'] + $operand['options'];
        $option = static fn(string $name): string => (string) ($options[$name] ?? '');
        $written = (string) $number;
        [$whole, $fraction] = str_contains($written, '.') ? explode('.', $written, 2) : [$written, '0'];
        [$text, $keys] = match ($option('decimalPlaces')) {
            '', '0' => [$whole, ['1']],
            '1' => ["{$whole}." . $fraction[0], ['1.0', '1']],
            default => [null, null],
        };
        if ($text === null) {
            return 'bad_option';
        }
        $errors = [];
        [$writes, $chooses] = match ($option('fails')) {
            '', 'never' => [$writes, $chooses],
            'format' => [false, $chooses],
            'select' => [$writes, false],
            'always' => [false, false],
            default => (static function () use (&$errors, $writes, $chooses): array {
                $errors[] = 'bad_option';

                return [$writes, $chooses];
            })(),
        };

        return [
            'value' => $number,
            'options' => $options,
            'text' => $writes ? $text : null,
            'text_error' => $writes ? null : 'bad_option',
            'chooses' => $chooses === true ? ($written === '1' ? $keys : []) : null,
            'direction' => null,
            'errors' => $errors,
        ];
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
        self::assertContainsOnlyArray($samples);

        return (object) $samples;
    }

    /**
     * Each error as a vector writes it: its kind, where it starts and where it ends.
     *
     * @return list<list<mixed>>
     */
    private static function errors(mixed $errors): array
    {
        self::assertIsList($errors);

        return array_map(static function (mixed $error): array {
            self::assertIsArray($error);

            return [$error['kind'] ?? null, $error['start'] ?? null, $error['end'] ?? null];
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
