<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Reference;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Sighting;
use Lunarlight\Redact\Spelling;
use Lunarlight\Redact\Stream;
use Lunarlight\Redact\TooMany;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Moving;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use stdClass;
use TypeError;
use ValueError;

/**
 * Every vector under `vectors/redact/`, answered by the extension's classes as the crate's own
 * runner answers it. A gate's check is its `finds`: a text it finds a secret in is refused as a
 * leak, and any other is the text checked. What an input holds, and what is checked beside the
 * answer, is in `vectors/redact/README.md`.
 */
final class RedactVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

    /** What a vector says a text a gate finds a secret in is refused as. */
    private const string LEAK = 'leak';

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
     * The slow vectors, answered as every other is. They are a group of their own, which a run
     * for each mutant leaves out: the bound they hold is held by `FailuresTest` too.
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
                $input->has('reference') => ['ok' => ['is' => Reference::is($input->text('reference'))]],
                $input->has('holds') => ['ok' => [
                    'is' => self::keys($input->object('keys'))->holds($input->text('holds')),
                ]],
                $input->has('gate') => self::gated($input),
                $input->has('alike') => ['ok' => self::compared($input->object('alike'))],
                $input->has('learned') => self::learning($input),
                default => self::redacted($input),
            };
        } catch (InvalidRule $refused) {
            return ['error' => $refused->reason];
        }
    }

    /** @return array<string, list<string>> every spelling of a value, as it is and in either case */
    private static function spelled(string $value): array
    {
        return [
            'spellings' => Spelling::spellings($value, false),
            'either_case' => Spelling::spellings($value, true),
        ];
    }

    /**
     * What a gate of the secrets `input` gives answers.
     *
     * @return array<string, mixed>
     *
     * @throws InvalidRule
     */
    private static function gated(Input $input): array
    {
        $gate = new Gate($input->texts('gate'));
        $finds = $input->maybe('finds');
        $checked = $input->maybe('checked');
        $redacted = $input->maybe('redacted');
        if ($finds !== null) {
            return ['ok' => $gate->finds($finds)];
        }
        $checked ??= self::redactor($input->object('rules'))->text(
            $redacted ?? self::fail('there is nothing to check'),
        );

        return $gate->finds($checked) ? ['error' => self::LEAK] : ['ok' => ['text' => $checked]];
    }

    /** @return array{difference: ?list<string>} the first difference of two values, as `given` compares them */
    private static function compared(Input $given): array
    {
        [$uuids, $hex, $moments] = [true, [32], true];
        if ($given->has('fresh')) {
            $fresh = $given->object('fresh');
            $uuids = $fresh->any('uuids') !== false;
            $moments = $fresh->any('moments') !== false;
            $hex = [];
            foreach ($fresh->has('hex') ? $fresh->list('hex') : [32] as $digits) {
                self::assertIsInt($digits);
                $hex[] = $digits;
            }
        }
        $alike = new Alike($uuids, $hex, $moments);

        return ['difference' => $alike->difference($given->any('held'), $given->any('taken'))?->pointers];
    }

    /**
     * What the redactor answers.
     *
     * @return array<string, mixed>
     *
     * @throws InvalidRule
     */
    private static function redacted(Input $input): array
    {
        $text = $input->maybe('text');
        $taken = $input->maybe('taken');
        $scan = $input->maybe('scan');
        $value = $input->any('value');
        $pieces = $input->texts('pieces');
        $longest = $input->has('longest_line') ? $input->number('longest_line') : Redactor::LONGEST_LINE;
        $lines = $input->texts('lines');
        $redactor = self::redactor($input->object('rules'));
        try {
            return ['ok' => match (true) {
                $input->any('left_out') === true => $redactor->leftOut(),
                $text !== null => self::text($redactor, $text),
                $taken !== null => [
                    'text' => $redactor->text($taken),
                    'taken' => self::exposed($redactor->taken($taken)),
                ],
                $scan !== null => array_map(
                    static fn(Sighting $found): array => [
                        'rule' => $found->rule,
                        'offset' => $found->offset,
                        'line' => $found->line,
                    ],
                    $redactor->scan($scan),
                ),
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

    /**
     * The values of what a redactor took out of a text, which it answers as secrets.
     *
     * @param list<Secret> $taken
     *
     * @return list<string>
     */
    private static function exposed(array $taken): array
    {
        return array_map(static fn(Secret $secret): string => $secret->expose(), $taken);
    }

    /**
     * A text redacted, which is redacted again to itself, and streamed cut at every byte to the
     * same answer.
     *
     * @return array<string, mixed>
     */
    private static function text(Redactor $redactor, string $text): array
    {
        $report = new Report();
        $once = $redactor->text($text, $report);
        $again = new Report();
        self::assertSame($once, $redactor->text($once, $again));
        self::assertCount(0, $again);

        $answer = ['text' => $once, 'report' => $report];
        // A stream removes a line past its bound, and a text has none. So one that is longer is read
        // by a stream that holds all of it, cut at a few places.
        $length = \strlen($text);
        $isLong = $length > Redactor::LONGEST_LINE;
        for ($at = 0; $at <= $length; $at += $isLong ? intdiv($length, 16) + 1 : 1) {
            $streamed = self::streamed(
                $redactor->stream(max($length, Redactor::LONGEST_LINE)),
                [substr($text, 0, $at), substr($text, $at)],
            );
            // A report shows what it counted as JSON alone.
            self::assertSame(Vector::json($answer), Vector::json($streamed), "cut at {$at}");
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

    /**
     * A redactor of its marker, keys, shapes and known values, named where the rules say so, each
     * left to what ships where the rules leave it out.
     *
     * @throws InvalidRule
     */
    private static function redactor(Input $rules): Redactor
    {
        return new Redactor(self::rules($rules));
    }

    /**
     * What a redactor is made with: its marker, keys, shapes and known values, named where the
     * rules say so, and the key its markers are drawn with, each left to what ships where the rules
     * leave it out.
     */
    private static function rules(Input $rules): Rules
    {
        $keys = $rules->has('keys') ? self::keys($rules->object('keys')) : null;
        $marker = $rules->maybe('marker') ?? '[REDACTED]';
        // Each value no name is given, and a list of the values of each name, in the order the
        // rules give them: a name keeps the place of its first value, which its list fills.
        $known = [];
        $named = [];
        $replaced = [];
        foreach ($rules->objects('known') as $each) {
            $name = $each->maybe('name');
            $replacement = $each->maybe('replacement');
            if ($replacement !== null) {
                $value = $each->text('value');
                $replaced[] = [$replacement, $name === null ? [$value] : [$name => $value]];
                continue;
            }
            if ($name === null) {
                $known[] = $each->text('value');
            } else {
                $known[$name] ??= [];
                $named[$name][] = $each->text('value');
            }
        }
        foreach ($named as $name => $values) {
            $known[$name] = $values;
        }
        $shapes = array_map(
            static fn(Input $shape): Shape => $shape->has('after')
                ? Shape::segmentAfter($shape->text('name'), $shape->text('after'))
                : new Shape(
                    $shape->text('name'),
                    $shape->text('pattern'),
                    self::proof($shape),
                    $shape->maybe('checksum'),
                ),
            $rules->objects('shapes'),
        );

        $made = new Rules(
            marker: $marker,
            keys: $keys,
            shapes: $rules->has('shapes') ? $shapes : null,
            known: $known,
            namedKnown: $rules->any('named_known') === true,
            references: $rules->has('references') ? self::keys($rules->object('references')) : null,
            handed: $rules->texts('handed'),
        );
        foreach ($replaced as [$replacement, $values]) {
            $made = $made->withKnownAs($replacement, $values);
        }
        if ($rules->has('shortest_known')) {
            $made = $made->withShortestKnown($rules->number('shortest_known'));
        }
        $key = $rules->maybe('marker_key');

        return $key === null ? $made : $made->withMarkerKey($key);
    }

    /**
     * What proves a shape: a pattern, several, or none.
     *
     * @return string|list<string>|null
     */
    private static function proof(Input $shape): string|array|null
    {
        return \is_array($shape->any('proof')) ? $shape->texts('proof') : $shape->maybe('proof');
    }

    /**
     * The answer of each step to values learned as `input` says, by a clock that each `at` step
     * sets, or the refusal of how they are to be held.
     *
     * @return array<string, mixed>
     *
     * @throws InvalidRule
     */
    private static function learning(Input $input): array
    {
        $given = $input->object('learned');
        $learned = new Learned($given->number('shortest'), self::rules($input->object('rules')));
        $clock = null;
        if (!$given->has('timed')) {
            self::assertSame($learned, $learned->forGood());
        } elseif ($given->text('timed') !== 'system') {
            // A timed of system leaves the clock the values are made with.
            $clock = Moving::at($given->text('timed'));
            self::assertSame($learned, $learned->timed($clock));
        }
        if ($given->has('many')) {
            $learned->crowdedPast($given->number('many'));
        }
        try {
            if ($given->has('margin')) {
                $learned->margin($given->real('margin'));
            }
            if ($given->has('retained')) {
                $learned->retained($given->real('retained'));
            }
        } catch (ValueError) {
            // A length of time the values cannot be held for, before any step is taken.
            self::assertSame([], $input->any('steps'));

            return ['error' => 'request'];
        }
        if ($given->any('spelled') === true) {
            $learned->spelled();
        }

        return ['ok' => array_map(
            static fn(Input $step): mixed => self::step($learned, $clock, $step),
            $input->objects('steps'),
        )];
    }

    /**
     * What one step of `learning` answers: null for one that tells, and what is asked for one that
     * asks.
     *
     * @throws InvalidRule
     */
    private static function step(Learned $learned, ?Moving $clock, Input $step): mixed
    {
        $asked = ['crowded' => $step->has('crowded'), 'many' => $step->has('many')];
        // A step that asks is an object of one key whose value is null, which is read all the same.
        $step->any('crowded');
        $step->any('many');
        if ($step->has('keep')) {
            $learned->keep(self::carried($step->object('keep')));
        } elseif ($step->has('keep_until')) {
            $until = $step->object('keep_until');
            $learned->keepUntil(self::secret($until, false), new DateTimeImmutable($until->text('expires')));
        } elseif ($step->has('sent')) {
            $learned->sent(array_reduce(
                $step->objects('sent'),
                static fn(SecretText $sent, Input $piece): SecretText => $piece->has('plain')
                    ? $sent->and($piece->text('plain'))
                    : $sent->andSecret(self::carried($piece->object('secret'))),
                SecretText::empty(),
            ));
        } elseif ($step->has('at')) {
            self::moved($learned, $clock ?? self::fail('a clock is set where there is none'), $step->maybe('at'));
        } else {
            return match (true) {
                $asked['crowded'] => $learned->crowded(),
                $asked['many'] => $learned->many(),
                // The text is read first, as rules no redactor is made of are refused by the redactor.
                $step->has('text') => self::redactedBy($learned, $step->text('text')),
                default => self::fail('no step'),
            };
        }

        return null;
    }

    /**
     * Sets `clock` to `at`, or past the last instant the engine reads where it is null: what reads
     * that is refused, and lets no value go.
     */
    private static function moved(Learned $learned, Moving $clock, ?string $at): void
    {
        if ($at !== null) {
            $clock->move($at);

            return;
        }
        $clock->movePast();
        try {
            $learned->crowded();
        } catch (TypeError) {
            return;
        }
        self::fail('a time past the last there is was told');
    }

    /**
     * `text` redacted by a redactor of what `learned` holds now.
     *
     * @return array<string, mixed>
     *
     * @throws InvalidRule
     */
    private static function redactedBy(Learned $learned, string $text): array
    {
        return self::text($learned->redactor(), $text);
    }

    /** The secret `given` names, carrying when it expires where it says. */
    private static function carried(Input $given): Secret
    {
        return self::secret($given, true);
    }

    /** The secret `given` names, carrying when it expires where `expiring` and it says. */
    private static function secret(Input $given, bool $expiring): Secret
    {
        $secret = new Secret($given->text('value'), $given->maybe('name'));
        $expires = $expiring ? $given->maybe('expires') : null;

        return $expires === null ? $secret : $secret->withExpires(new DateTimeImmutable($expires));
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
