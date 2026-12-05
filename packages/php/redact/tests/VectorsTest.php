<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Stream;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;

/** What an input holds, and what is checked beside the answer, is in `vectors/redact/README.md`. */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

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

        return ['ok' => match (true) {
            $text !== null => self::text($redactor, $text),
            $input->has('value') => self::value($redactor, $value),
            $input->has('pieces') => self::streamed($redactor->stream($longest), $pieces),
            $lines !== [] => array_values(array_filter(
                $lines,
                static fn(string $line): bool => $redactor->text($line) !== $line,
            )),
            default => self::fail('there is nothing to redact'),
        }];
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
