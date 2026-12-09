<?php

declare(strict_types=1);

namespace Lunarlight\Schedule\Tests;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Field;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Each vector of `vectors/schedule/`, answered as the Rust crate's `tests/vectors.rs` describes
 * them, each zone read from the time zone database PHP carries.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'schedule';

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match (true) {
                $input->has('text') => self::read($input->text('text')),
                $input->has('cron') => self::fired($input),
                default => self::windowed($input),
            }];
        } catch (ScheduleError $error) {
            return ['error' => $error->kind];
        }
    }

    /** @return array<string, mixed> */
    private static function read(string $text): array
    {
        $cron = Cron::parse($text);
        $answer = [];
        foreach (Field::cases() as $field) {
            $answer[$field->value] = $cron->values($field);
        }
        $answer['either_day'] = $cron->eitherDay();

        return $answer;
    }

    /** @return list<string> */
    private static function fired(Input $input): array
    {
        $schedule = new Schedule(Cron::parse($input->text('cron')), new DateTimeZone($input->text('zone')));
        $count = $input->number('count');
        $times = [];
        foreach ($schedule->fires(self::instant($input->text('after'))) as $at) {
            if (\count($times) === $count) {
                break;
            }
            $times[] = self::written($at);
        }

        return $times;
    }

    /** @return list<array<string, mixed>> */
    private static function windowed(Input $input): array
    {
        $instants = $input->texts('at');
        $window = Quiet::parse($input->text('window'), new DateTimeZone($input->text('zone')));
        $answers = [];
        foreach ($instants as $written) {
            $at = self::instant($written);
            $stretch = $window->stretch($at) ?? throw new RuntimeException("{$written} has no stretch");
            self::assertSame($stretch->holds($at), $window->holds($at));
            $answers[] = [
                'holds' => $stretch->holds($at),
                'start' => self::written($stretch->start),
                'end' => self::written($stretch->end),
            ];
        }

        return $answers;
    }

    private static function instant(string $written): DateTimeImmutable
    {
        return new DateTimeImmutable($written);
    }

    private static function written(DateTimeImmutable $at): string
    {
        return $at->setTimezone(new DateTimeZone('UTC'))->format('Y-m-d\TH:i:s\Z');
    }
}
