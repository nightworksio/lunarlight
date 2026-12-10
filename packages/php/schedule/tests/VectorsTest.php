<?php

declare(strict_types=1);

namespace Lunarlight\Schedule\Tests;

use DateTimeImmutable;
use DateTimeZone;
use LogicException;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Field;
use Lunarlight\Schedule\Gap;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;
use Lunarlight\Schedule\Wall;
use Lunarlight\Schedule\Zone;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/schedule/`, answered as the Rust crate's `tests/vectors.rs` describes
 * them, each zone read from the time zone database PHP carries. A case's kind is the directory
 * its path begins with, `cron/`, `fires/`, `quiet/` or `instant/`, and a case of any other is
 * refused rather than answered as one it resembles. A refusal about a field names it beside its
 * kind.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'schedule';

    /** The kinds of case, each by the directory its path begins with. */
    private const array KINDS = ['cron', 'fires', 'quiet', 'instant'];

    /** The kind of the case that is answered. */
    private string $kind = '';

    #[DataProvider('vectors')]
    #[Override]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->kind = explode('/', substr($path, \strlen(Files::repository('vectors/schedule/'))))[0];
        parent::testTheVectorIsAnswered($path);
    }

    public function testEveryKindOfCaseIsAnswered(): void
    {
        $cases = array_keys(self::vectors());
        foreach (self::KINDS as $kind) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, "{$kind}/")),
                $kind,
            );
        }
    }

    /** A case of a kind this runner does not know is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->kind = 'next';
        $this->expectException(LogicException::class);
        $this->answer(Vector::read(array_values(self::vectors())[0][0])->input);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind) {
                'cron' => self::read($input->text('text')),
                'fires' => self::fired($input),
                'quiet' => self::windowed($input),
                'instant' => self::placed($input),
                default => throw new LogicException("{$this->kind}/ is no kind of case this runner knows"),
            }];
        } catch (ScheduleError $error) {
            return $error->field === null
                ? ['error' => $error->kind]
                : ['error' => $error->kind, 'field' => $error->field->value];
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

    /** The instant a wall clock stands for in a zone, or nothing past what `jiff` holds. */
    private static function placed(Input $input): ?string
    {
        $zone = new DateTimeZone($input->text('zone'));
        $pattern = '/^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)$/D';
        self::assertSame(1, preg_match($pattern, $input->text('wall'), $part));
        [, $year, $month, $day, $hour, $minute, $second] = $part;
        $wall = new Wall((int) $year, (int) $month, (int) $day, (int) $hour, (int) $minute, (int) $second);
        $at = Zone::instant($zone, $wall, Gap::from($input->text('gap')));

        return $at === null ? null : self::written(new DateTimeImmutable("@{$at}"));
    }

    private static function instant(string $written): DateTimeImmutable
    {
        return new DateTimeImmutable($written);
    }

    /** `at` as `jiff` writes an instant: a year outside 0 to 9999 with its sign and six digits. */
    private static function written(DateTimeImmutable $at): string
    {
        $utc = $at->setTimezone(new DateTimeZone('UTC'));
        $year = (int) $utc->format('Y');
        $written = $year >= 0 && $year <= 9999 ? $utc->format('Y') : \sprintf('%+07d', $year);

        return $written . $utc->format('-m-d\TH:i:s\Z');
    }
}
