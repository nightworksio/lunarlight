<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Closure;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Sample;
use Lunarlight\MessageFormat\Samples;
use Lunarlight\MessageFormat\Unevaluable;
use Lunarlight\MessageFormat\Unreadable;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use PHPUnit\Framework\Attributes\DataProvider;
use ValueError;

/** What an input holds is in `vectors/messageformat/README.md`. */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'messageformat';

    /**
     * What the vector that is answered expects of each message it writes: what is asked of a
     * message is what its answer has.
     *
     * @var list<mixed>
     */
    private static array $expected = [];

    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $expected = json_decode(Vector::json(Vector::read($path)->expect), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($expected);
        self::$expected = array_values(\is_array($expected['ok'] ?? null) ? $expected['ok'] : []);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $syntax = $input->maybe('syntax') ?? 'mf2';
        $read = static fn(string $text): Message => Message::parse($text, $syntax);
        foreach (['parse', 'arguments'] as $asked) {
            if ($input->has($asked)) {
                return ['ok' => self::texts($input->texts($asked), $asked === 'parse'
                    ? static fn(string $text): mixed => self::parsed($text, $syntax)
                    : static fn(string $text): object => (object) array_map(
                        static fn(array $argument): array => [$argument['kinds'], $argument['start'], $argument['end']],
                        $read($text)->arguments(),
                    ))];
            }
        }
        if ($input->has('check')) {
            return ['ok' => self::each($input, 'check', static fn(string $locale, array $texts): object => self::texts(
                $texts,
                static fn(string $text): array => self::findings($read($text)->check($locale)),
            ))];
        }
        if ($input->has('compare')) {
            return ['ok' => self::each(
                $input,
                'compare',
                static fn(string $source, array $texts): object => self::texts(
                    $texts,
                    static fn(string $text): array => self::findings($read($text)->compare($read($source))),
                ),
            )];
        }
        if ($input->has('format')) {
            $asked = $input->objects('format');
            self::assertCount(\count($asked), self::$expected);

            return ['ok' => array_map(
                static fn(Input $asked, mixed $expected): array => self::written($asked, (array) $expected, $syntax),
                $asked,
                self::$expected,
            )];
        }
        foreach (['cardinal', 'ordinal'] as $kind) {
            if ($input->has($kind)) {
                return ['ok' => self::each(
                    $input,
                    $kind,
                    static function (string $locale, array $texts) use ($kind): object {
                        $rules = $kind === 'cardinal' ? PluralRules::cardinal($locale) : PluralRules::ordinal($locale);

                        return self::texts($texts, $rules->category(...));
                    },
                )];
            }
        }
        if ($input->has('plural_samples')) {
            $samples = static fn(string $kind, string $locale): object => (object) array_map(
                static fn(Samples $samples): array => [
                    'integers' => self::samples($samples->integers),
                    'more_integers' => $samples->moreIntegers,
                    'decimals' => self::samples($samples->decimals),
                    'more_decimals' => $samples->moreDecimals,
                ],
                ($kind === 'cardinal' ? PluralRules::cardinal($locale) : PluralRules::ordinal($locale))->samples(),
            );

            return ['ok' => self::each(
                $input,
                'plural_samples',
                static fn(string $kind, array $locales): array => array_combine($locales, array_map(
                    static fn(string $locale): object => $samples($kind, $locale),
                    $locales,
                )),
            )];
        }
        if ($input->has('plural_forms')) {
            return ['ok' => self::texts($input->texts('plural_forms'), static fn(string $text): mixed => self::forms(
                static fn(): PluralForms => PluralForms::parse($text),
            ))];
        }
        if ($input->has('plural_header')) {
            return ['ok' => self::texts($input->texts('plural_header'), static fn(string $text): mixed => self::forms(
                static fn(): ?PluralForms => PluralForms::fromHeader($text),
            ))];
        }
        if ($input->has('plural_evaluate')) {
            return ['ok' => self::each(
                $input,
                'plural_evaluate',
                static function (string $value, array $texts): object {
                    $forms = PluralForms::parse($value);

                    return self::texts($texts, static function (string $count) use ($forms): array|string {
                        try {
                            $value = $forms->evaluate($count);
                        } catch (Unevaluable $unevaluable) {
                            $value = $unevaluable->kind;
                        } catch (ValueError $refused) {
                            self::assertSame(
                                $refused->getMessage(),
                                self::refused(static fn(): int => $forms->form($count)),
                            );

                            return $refused->getMessage();
                        }

                        return [$value, $forms->form($count)];
                    });
                },
            )];
        }

        return ['ok' => self::each(
            $input,
            'plural_categories',
            static fn(string $locale, array $texts): object => self::texts(
                $texts,
                static function (string $value) use ($locale): array {
                    $mapping = PluralForms::parse($value)->categories($locale);
                    $findings = array_map(static fn(array $finding): array => array_values(array_filter(
                        [$finding['kind'], $finding['count'] ?? $finding['form'] ?? $finding['category'] ?? null,
                            $finding['error'] ?? $finding['value'] ?? $finding['categories'] ?? $finding['forms']
                                ?? null],
                        static fn(mixed $field): bool => $field !== null,
                    )), $mapping['findings']);

                    return ['forms' => $mapping['forms'], 'names' => $mapping['names'], 'findings' => $findings];
                },
            ),
        )];
    }

    /** `true`, or the errors of a message that cannot be read. */
    private static function parsed(string $text, string $syntax): mixed
    {
        try {
            Message::parse($text, $syntax);

            return true;
        } catch (Unreadable $unreadable) {
            return self::errors($unreadable->errors);
        }
    }

    /**
     * A header as it is written back, or its error, or nothing where there is no header.
     *
     * @param Closure(): ?PluralForms $read
     */
    private static function forms(Closure $read): mixed
    {
        try {
            $forms = $read();

            return $forms === null ? null : (string) $forms;
        } catch (Unreadable $unreadable) {
            return self::errors($unreadable->errors)[0];
        }
    }

    /**
     * @param list<array{end: int, kind: string, start: int}> $errors
     *
     * @return list<array{string, int, int}>
     */
    private static function errors(array $errors): array
    {
        return array_map(static fn(array $error): array => [$error['kind'], $error['start'], $error['end']], $errors);
    }

    /**
     * @param list<array{end: int, kind: string, name: string, start: int}> $findings
     *
     * @return list<array{string, string, int, int}>
     */
    private static function findings(array $findings): array
    {
        return array_map(
            static fn(array $finding): array => [
                $finding['kind'],
                $finding['name'],
                $finding['start'],
                $finding['end'],
            ],
            $findings,
        );
    }

    /**
     * What is asked of a message that is written: all that its answer has. An engine without
     * the data of how a locale writes what the message needs answers what is expected, as the
     * vectors' README says.
     *
     * @param array<array-key, mixed> $expected
     *
     * @return array<array-key, mixed>
     */
    private static function written(Input $asked, array $expected, string $syntax): array
    {
        $text = $asked->text('message');
        $locale = $asked->maybe('locale') ?? 'en';
        $isolate = $asked->any('isolate');
        $needs = $asked->maybe('needs');
        $arguments = [];
        foreach ((array) $asked->any('arguments') as $name => $value) {
            $arguments[$name] = $value;
        }
        if ($needs !== null && !Formatter::localizes()) {
            return $expected;
        }
        $formatter = new Formatter($locale, \is_bool($isolate) ? $isolate : null, Tested::call(...));
        try {
            $formatted = $formatter->format(Message::parse($text, $syntax), $arguments);
            $parts = $formatted->parts();
            $errors = $formatted->errors();
            $written = (string) $formatted;
        } catch (Unreadable $unreadable) {
            [$parts, $errors] = [[], $unreadable->errors];
            $written = '';
        }
        $answer = [];
        foreach ($expected as $question => $wanted) {
            $answer[$question] = match ($question) {
                'text' => $written,
                'parts' => $parts,
                'errors' => self::errors($errors),
                'an_error' => array_intersect(
                    array_filter((array) $wanted, is_string(...)),
                    array_column($errors, 'kind'),
                ) !== []
                    ? $wanted
                    : array_column($errors, 'kind'),
                default => self::fail("{$question} is nothing to ask"),
            };
        }

        return $answer;
    }

    /**
     * Samples as CLDR writes them: a number, or a range as `first~last`.
     *
     * @param list<Sample> $samples
     *
     * @return list<string>
     */
    private static function samples(array $samples): array
    {
        return array_map(
            static fn(Sample $sample): string => $sample->first === $sample->last
                ? $sample->first
                : "{$sample->first}~{$sample->last}",
            $samples,
        );
    }

    /**
     * What `answer` gives for each entry of an object, under its name.
     *
     * @param Closure(string, list<string>): mixed $answer
     *
     * @return array<string, mixed>
     */
    private static function each(Input $input, string $asked, Closure $answer): array
    {
        $answers = [];
        foreach ((array) $input->any($asked) as $name => $texts) {
            self::assertIsArray($texts);
            $answers[(string) $name] = $answer((string) $name, array_values(array_map(
                static fn(mixed $text): string => \is_string($text) ? $text : self::fail('a text was expected'),
                $texts,
            )));
        }

        return $answers;
    }

    /**
     * What `answer` gives for each of the texts, under the text.
     *
     * @param list<string> $texts
     * @param Closure(string): mixed $answer
     *
     * @return object an object, which a text that is a number is a name of too
     */
    private static function texts(array $texts, Closure $answer): object
    {
        $answers = [];
        foreach ($texts as $text) {
            $answers[$text] = $answer($text);
        }

        return (object) $answers;
    }

    /** The message `asked` refuses with, which it must. */
    private static function refused(Closure $asked): string
    {
        try {
            $asked();
        } catch (ValueError $refused) {
            return $refused->getMessage();
        }
        self::fail('what was asked was answered');
    }
}
