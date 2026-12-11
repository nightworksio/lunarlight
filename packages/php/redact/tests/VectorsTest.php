<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Checksum;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Leak;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Spelling;
use Lunarlight\Redact\Stream;
use Lunarlight\Redact\TooMany;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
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

    /** @return list<string> every vector, the slow ones among them */
    #[Override]
    public static function allAnswered(): array
    {
        return array_map(strval(...), array_keys(parent::vectors()));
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
        try {
            return match (true) {
                $input->has('spell') => ['ok' => self::spelled($input->text('spell'))],
                $input->has('gate') => ['ok' => self::gated($input)],
                $input->has('alike') => ['ok' => self::compared($input->object('alike'))],
                $input->has('learned') => ['ok' => self::learning($input)],
                default => $this->redacted($input),
            };
        } catch (InvalidRule $refused) {
            return ['error' => $refused->kind];
        } catch (Leak) {
            return ['error' => Leak::KIND];
        }
    }

    /** @return array<string, list<string>> every spelling of a value, as it is and in either case */
    private static function spelled(string $value): array
    {
        return [
            'spellings' => self::exposed(Spelling::spellings(Secret::of($value))),
            'either_case' => self::exposed(Spelling::spellingsInEitherCase(Secret::of($value))),
        ];
    }

    /**
     * @param list<Secret> $secrets
     *
     * @return list<string>
     */
    private static function exposed(array $secrets): array
    {
        return array_map(static fn(Secret $secret): string => $secret->expose(), $secrets);
    }

    /**
     * What a gate of the secrets `input` gives answers.
     *
     * @throws InvalidRule
     * @throws Leak
     */
    private static function gated(Input $input): mixed
    {
        $gate = new Gate(...array_map(Secret::of(...), $input->texts('gate')));
        $finds = $input->maybe('finds');
        $checked = $input->maybe('checked');
        $redacted = $input->maybe('redacted');
        if ($finds !== null) {
            return $gate->finds($finds);
        }
        $checked = $checked === null
            ? $gate->redacted(
                self::redactor($input->object('rules')),
                $redacted ?? self::fail('there is nothing to check'),
            )
            : $gate->check($checked);
        self::assertSame(json_encode($checked->text), json_encode($checked));
        self::assertSame($checked->text, (string) $checked);

        return ['text' => $checked->text];
    }

    /** @return array{difference: ?list<string>} the first difference of two values, as `given` compares them */
    private static function compared(Input $given): array
    {
        $alike = new Alike();
        if ($given->has('fresh')) {
            $fresh = $given->object('fresh');
            $alike = Alike::exact();
            $alike = $fresh->any('uuids') === false ? $alike : $alike->uuids();
            $alike = $fresh->any('moments') === false ? $alike : $alike->moments();
            $hex = $fresh->has('hex') ? $fresh->list('hex') : [32];
            foreach ($hex as $digits) {
                self::assertIsInt($digits);
                $alike = $alike->hex($digits);
            }
        }

        return ['difference' => $alike->difference($given->any('held'), $given->any('taken'))?->pointers];
    }

    private static function secret(Input $given): Secret
    {
        $name = $given->maybe('name');

        return $name === null ? Secret::of($given->text('value')) : Secret::named($name, $given->text('value'));
    }

    /**
     * The answer of each step to values learned as `input` says.
     *
     * @return list<mixed>
     *
     * @throws InvalidRule
     */
    private static function learning(Input $input): array
    {
        $rules = $input->object('rules');
        [$marker, $keys, $shapes, $known] = self::rules($rules);
        $given = $input->object('learned');
        $learned = new Learned($given->number('shortest'), $marker, $keys, $shapes, $known);
        $clock = null;
        if ($given->has('timed')) {
            $clock = new StoppedClock(new DateTimeImmutable($given->text('timed')));
            $learned->timed($clock);
        }
        if ($given->has('many')) {
            $learned->crowdedPast($given->number('many'));
        }
        if ($given->has('margin')) {
            $learned->margin($given->number('margin'));
        }
        if ($given->has('retained')) {
            $learned->retained($given->number('retained'));
        }
        if ($given->any('spelled') === true) {
            $learned->spelled();
        }
        return array_map(
            static fn(Input $step): mixed => self::step($learned, $clock, $step),
            $input->objects('steps'),
        );
    }

    /**
     * What one step answers.
     *
     * @throws InvalidRule
     */
    private static function step(Learned $learned, ?StoppedClock $clock, Input $step): mixed
    {
        if ($step->has('keep')) {
            $learned->keep(self::secret($step->object('keep')));
        } elseif ($step->has('keep_until')) {
            $until = $step->object('keep_until');
            $learned->keepUntil(self::secret($until), new DateTimeImmutable($until->text('expires')));
        } elseif ($step->has('sent')) {
            $learned->sent(array_reduce(
                $step->objects('sent'),
                static fn(SecretText $text, Input $piece): SecretText => $piece->has('plain')
                    ? $text->then($piece->text('plain'))
                    : $text->thenSecret(self::secret($piece->object('secret'))),
                SecretText::empty(),
            ));
        } elseif ($step->has('at')) {
            ($clock ?? self::fail('a clock is set where there is none'))->set(new DateTimeImmutable($step->text('at')));
        } elseif ($step->has('crowded')) {
            // The step holds nothing but its name.
            self::assertNull($step->any('crowded'));

            return $learned->crowded();
        } else {
            // Read before the redactor is asked for, which may be refused.
            $text = $step->text('text');

            return self::text($learned->redactor(), $text);
        }

        return null;
    }

    /**
     * What the redactor answers.
     *
     * @return array<string, mixed>
     *
     * @throws InvalidRule
     */
    private function redacted(Input $input): array
    {
        $text = $input->maybe('text');
        $value = $input->any('value');
        $pieces = $input->texts('pieces');
        $longest = $input->has('longest_line') ? $input->number('longest_line') : Redactor::LONGEST_LINE;
        $lines = $input->texts('lines');
        $redactor = self::redactor($input->object('rules'));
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
        while (
            ($within === 'list' ? \is_array($value) : $value instanceof stdClass)
            && array_keys((array) $value) === [$key]
        ) {
            ++$levels;
            $value = ((array) $value)[$key];
        }

        return [
            'nested' => $described + ['levels' => $levels, 'within' => $within, 'value' => $value],
            'report' => $answer['report'],
        ];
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

    /** @throws InvalidRule */
    private static function redactor(Input $rules): Redactor
    {
        return new Redactor(...self::rules($rules));
    }

    /**
     * What a redactor is made of: its marker, keys, shapes and known values.
     *
     * @return array{string, ?Keys, ?list<Shape>, array<string>}
     *
     * @throws InvalidRule
     */
    private static function rules(Input $rules): array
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
                self::checksum($shape->maybe('checksum')),
            ),
            $rules->objects('shapes'),
        );

        return [$marker, $keys, $rules->has('shapes') ? $shapes : null, $known];
    }

    /** The checksum `name` names, which has to be one there is. */
    private static function checksum(?string $name): ?Checksum
    {
        return $name === null ? null : Checksum::from($name);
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
