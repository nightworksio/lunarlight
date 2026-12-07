<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Stream;
use Lunarlight\Redact\TooMany;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use stdClass;

/** What an input holds, and what is checked beside the answer, is in `vectors/redact/README.md`. */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

    /** The vectors of the size bound, which take minutes where the others take a moment. */
    private const string SLOW = 'size/';

    /** @return array<string, array{string}> every vector but the slow ones */
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            static fn(string $case): bool => !str_starts_with($case, self::SLOW),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /** @return array<string, array{string}> */
    public static function slow(): array
    {
        return array_diff_key(parent::vectors(), self::vectors());
    }

    /**
     * The slow vectors, answered as every other is. They are a group of their own, which a
     * run for each mutant leaves out: the bound they hold is held by `RedactorTest` too.
     */
    #[DataProvider('slow')]
    #[Group('slow')]
    public function testTheSlowVectorIsAnswered(string $path): void
    {
        $this->testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $text = $input->maybe('text');
        $value = $input->any('value');
        $pieces = $input->texts('pieces');
        $longest = $input->has('longest_line') ? $input->number('longest_line') : Redactor::LONGEST_LINE;
        $lines = $input->texts('lines');
        try {
            $redactor = self::redactor($input->object('rules'));
        } catch (InvalidRule $refused) {
            return ['error' => $refused->kind];
        }
        try {
            return ['ok' => match (true) {
                $text !== null => self::text($redactor, $text),
                $input->has('value') => self::value($redactor, $value),
                $input->has('nested') => self::nested($redactor, $input->object('nested')),
                $input->has('repeated') => self::repeated($redactor, $input->object('repeated')),
                $input->has('pieces') => self::streamed($redactor->stream($longest), $pieces),
                $lines !== [] => array_values(array_filter(
                    $lines,
                    static fn(string $line): bool => $redactor->text($line) !== $line,
                )),
                default => self::fail('there is nothing to redact'),
            }];
        } catch (TooMany) {
            return ['error' => TooMany::KIND];
        }
    }

    /** @return array<string, mixed> */
    private static function text(Redactor $redactor, string $text): array
    {
        $report = new Report();
        $once = $redactor->text($text, $report);
        $again = new Report();
        self::assertSame($once, $redactor->text($once, $again));
        self::assertCount(0, $again);

        $answer = ['text' => $once, 'report' => $report];
        for ($at = 0; $at <= \strlen($text); ++$at) {
            $streamed = self::streamed($redactor->stream(), [substr($text, 0, $at), substr($text, $at)]);
            self::assertEquals($answer, $streamed, "cut at {$at}");
        }

        return $answer;
    }

    /** @return array<string, mixed> */
    private static function value(Redactor $redactor, mixed $value): array
    {
        $report = new Report();
        $once = $redactor->value($value, $report);
        $again = new Report();
        self::assertSame(Vector::json($once), Vector::json($redactor->value($once, $again)));
        self::assertCount(0, $again);

        return ['value' => $once, 'report' => $report];
    }

    /**
     * A value too large for a vector to write out, made as the vector describes it, and its
     * answer described the same way. PHP holds one array in many places without copying it,
     * so the items are one and the same value.
     *
     * @return array<string, mixed>
     *
     * @throws TooMany
     */
    private static function repeated(Redactor $redactor, Input $repeated): array
    {
        $times = $repeated->number('times');
        self::assertGreaterThan(0, $times);
        $report = new Report();
        [$count, $one] = self::alike($redactor->value(array_fill(0, $times, $repeated->any('value')), $report));
        // The answer is redacted again as the list it was, and one list of it is held at a time:
        // a million values are megabytes, in any form.
        $again = new Report();
        [$same, $other] = self::alike($redactor->value(array_fill(0, $count, $one), $again));
        self::assertSame($count, $same);
        self::assertSame(Vector::json($one), Vector::json($other));
        self::assertCount(0, $again);

        return ['repeated' => ['times' => $count, 'value' => $one], 'report' => $report];
    }

    /**
     * How many items a list has, and the one they all are.
     *
     * @return array{int, mixed}
     */
    private static function alike(mixed $list): array
    {
        self::assertIsArray($list);
        self::assertTrue(array_is_list($list));
        self::assertNotSame([], $list);
        $one = serialize($list[0]);
        foreach ($list as $at => $item) {
            // As PHP writes them, which is fast: as JSON, a million of them take minutes.
            if (serialize($item) !== $one) {
                self::assertSame(Vector::json($list[0]), Vector::json($item), "item {$at}");
            }
        }

        return [\count($list), $list[0]];
    }

    /**
     * A value too deep for a vector to write out, made as the vector describes it, and
     * its answer described the same way.
     *
     * @return array<string, mixed>
     */
    private static function nested(Redactor $redactor, Input $nested): array
    {
        $under = $nested->maybe('under');
        $within = $nested->text('within');
        $value = $nested->any('value');
        for ($level = $nested->number('levels'); $level > 0; --$level) {
            $value = $within === 'list' ? [$value] : (object) ['a' => $value];
        }
        $answer = self::value($redactor, $under === null ? $value : (object) [$under => $value]);

        $value = $answer['value'];
        $described = [];
        if ($under !== null) {
            self::assertIsObject($value);
            self::assertSame([$under], array_keys((array) $value));
            $described['under'] = $under;
            $value = ((array) $value)[$under];
        }
        $levels = 0;
        $key = $within === 'list' ? 0 : 'a';
        while (($within === 'list' ? \is_array($value) : $value instanceof stdClass) && array_keys((array) $value) === [$key]) {
            ++$levels;
            $value = ((array) $value)[$key];
        }

        return ['nested' => $described + ['levels' => $levels, 'within' => $within, 'value' => $value], 'report' => $answer['report']];
    }

    /**
     * @param list<string> $pieces
     *
     * @return array<string, mixed>
     */
    private static function streamed(Stream $stream, array $pieces): array
    {
        return [
            'text' => implode('', array_map($stream->push(...), $pieces)) . $stream->finish(),
            'report' => $stream->report,
        ];
    }

    private static function redactor(Input $rules): Redactor
    {
        $keys = $rules->has('keys') ? self::keys($rules->object('keys')) : null;
        $marker = $rules->maybe('marker') ?? '[REDACTED]';
        $known = [];
        foreach ($rules->objects('known') as $each) {
            $name = $each->maybe('name');
            if ($name === null) {
                $known[] = $each->text('value');
            } else {
                $known[$name] = $each->text('value');
            }
        }
        $shapes = array_map(
            static fn(Input $shape): Shape => new Shape(
                $shape->text('name'),
                $shape->text('pattern'),
                $shape->maybe('proof'),
            ),
            $rules->objects('shapes'),
        );

        return new Redactor($marker, $keys, $rules->has('shapes') ? $shapes : null, $known);
    }

    private static function keys(Input $given): Keys
    {
        $keys = Keys::none();
        foreach ($given->texts('sets') as $set) {
            $keys = $keys->and(match ($set) {
                'credentials' => Keys::credentials(),
                'private_content' => Keys::privateContent(),
                'settings' => Keys::settings(),
                default => self::fail("{$set} is no set of keys"),
            });
        }

        return $keys
            ->named(...$given->texts('named'))
            ->holding(...$given->texts('holding'))
            ->ending(...$given->texts('ending'));
    }
}
