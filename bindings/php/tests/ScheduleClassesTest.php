<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use DateTimeZone;
use Error;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Days;
use Lunarlight\Schedule\Field;
use Lunarlight\Schedule\Fires;
use Lunarlight\Schedule\Gap;
use Lunarlight\Schedule\Interval;
use Lunarlight\Schedule\Part;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Reason;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;
use Lunarlight\Schedule\Stretch;
use Lunarlight\Schedule\Wall;
use Lunarlight\Schedule\Weekly;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Schedule\`, for what the vectors do not ask: the crate's tables, an
 * expression's minutes on a wall clock, a schedule told the time by a clock and walked over and
 * again, a window's end and its stretch made by hand, days and parts made of numbers, what a
 * refusal holds and explains, what is refused before the crate is asked, and that only the
 * extension makes an expression, a window, a part or a refusal.
 */
final class ScheduleClassesTest extends TestCase
{
    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('schedule');
        $shortcuts = [];
        foreach (Cron::shortcuts() as $shortcut => $expression) {
            $shortcuts[] = [$shortcut, $expression];
        }

        self::assertSame(
            [$tables['MOST_BYTES'], $tables['MOST_MINUTES'], $tables['SHORTCUTS']],
            [Cron::MOST_BYTES, Interval::MOST_MINUTES, $shortcuts],
        );
    }

    public function testAnExpressionNamesTheMinutesOfAWallClock(): void
    {
        $cron = Cron::parse('30 9 * * 1-5');

        self::assertSame([[30], [9], [1, 2, 3, 4, 5]], [
            $cron->values(Field::Minute),
            $cron->values(Field::Hour),
            $cron->values(Field::Weekday),
        ]);
        self::assertTrue($cron->names(new Wall(2026, 1, 12, 9, 30)));
        self::assertFalse($cron->names(new Wall(2026, 1, 11, 9, 30)));
        self::assertFalse($cron->names(new Wall(2026, 1, 12, 9, 31, 59)));
    }

    public function testAWallClockHoldsItsPartsAndRefusesWhatTheCalendarHasNot(): void
    {
        $wall = new Wall(-9999, 12, 31, 23, 59, 58);

        self::assertSame(
            [-9999, 12, 31, 23, 59, 58],
            [$wall->year, $wall->month, $wall->day, $wall->hour, $wall->minute, $wall->second],
        );
        self::assertSame(0, new Wall(2026, 1, 1, 0, 0)->second);
        $none = [[2026, 2, 29, 0, 0, 0], [10_000, 1, 1, 0, 0, 0], [2026, 1, 1, 24, 0, 0], [2026, 1, 1, 0, 0, 300]];
        foreach ($none as $parts) {
            try {
                new Wall(...$parts);
                self::fail(implode(' ', $parts) . ' is a wall clock');
            } catch (ValueError $refused) {
                self::assertSame(implode(' ', $parts) . ' is no time on a wall clock', $refused->getMessage());
            }
        }
    }

    public function testASchedulePlacesAndReadsAWallClockInItsZone(): void
    {
        $wall = Schedule::wallOf('Asia/Kolkata', new DateTimeImmutable('2026-01-01T00:00:59.900Z'));

        self::assertSame(
            [2026, 1, 1, 5, 30, 59],
            [$wall->year, $wall->month, $wall->day, $wall->hour, $wall->minute, $wall->second],
        );
        self::assertSame(
            ['2026-03-29T01:00:00+00:00', '2026-03-29T01:30:00+00:00', '2026-10-25T00:30:00+00:00'],
            [
                Schedule::instant('Europe/Amsterdam', new Wall(2026, 3, 29, 2, 30), Gap::Jump)?->format(DATE_ATOM),
                Schedule::instant('Europe/Amsterdam', new Wall(2026, 3, 29, 2, 30), Gap::Shift)?->format(DATE_ATOM),
                Schedule::instant('Europe/Amsterdam', new Wall(2026, 10, 25, 2, 30), Gap::Shift)?->format(DATE_ATOM),
            ],
        );
        self::assertNull(Schedule::instant('UTC', new Wall(9999, 12, 31, 23, 59), Gap::Jump));
    }

    public function testAScheduleIsToldTheTimeByAClockAndWalkedOverAgain(): void
    {
        $schedule = new Schedule(Cron::parse('@daily'), 'Europe/Amsterdam');
        $fires = $schedule->fires(new DateTimeImmutable('2026-01-01T12:00:00Z'));
        $walked = static function (Fires $fires): array {
            // Two steps and no more, whatever the walk says its count is, so a walk that never
            // moves on is told apart rather than walked forever.
            $times = [];
            $steps = 0;
            foreach ($fires as $count => $at) {
                $times[$count] = $at->format(DATE_ATOM);
                if (++$steps === 2) {
                    break;
                }
            }

            return $times;
        };

        self::assertSame('Europe/Amsterdam', $schedule->zone);
        self::assertSame([0], $schedule->cron->values(Field::Minute));
        self::assertSame(
            '2026-01-01T23:00:00+00:00',
            $schedule->next(Stopped::at('2026-01-01T12:00:00Z'))?->format(DATE_ATOM),
        );
        self::assertSame(
            '2026-01-01T23:00:00+00:00',
            $schedule->next(new StoppedClock(new DateTimeImmutable('2026-01-01T12:00:00Z')))?->format(DATE_ATOM),
        );
        self::assertInstanceOf(DateTimeImmutable::class, $schedule->next());
        $first = $walked($fires);
        self::assertSame([0 => '2026-01-01T23:00:00+00:00', 1 => '2026-01-02T23:00:00+00:00'], $first);
        self::assertSame($first, $walked($fires));
    }

    public function testAScheduleThatFiresNoMoreEndsItsWalk(): void
    {
        $schedule = new Schedule(Cron::parse('0 0 * * *'), 'UTC');
        $fires = $schedule->fires(new DateTimeImmutable('9999-12-29T12:00:00Z'));

        self::assertNull($schedule->nextAfter(new DateTimeImmutable('9999-12-30T00:00:00Z')));
        self::assertSame(
            '9999-12-30T00:00:00+00:00',
            $schedule->nextAfter(new DateTimeImmutable('9999-12-29T12:00:00Z'))?->format(DATE_ATOM),
        );
        self::assertSame(
            [0, true, '9999-12-30'],
            [$fires->key(), $fires->valid(), $fires->current()?->format('Y-m-d')],
        );
        $fires->next();
        self::assertSame([1, false, null], [$fires->key(), $fires->valid(), $fires->current()]);
        $fires->next();
        self::assertSame([2, false], [$fires->key(), $fires->valid()]);
        $fires->rewind();
        self::assertSame([0, true], [$fires->key(), $fires->valid()]);
    }

    public function testAnIntervalIsToldTheTimeByAClockAndWalkedOverAgain(): void
    {
        $every = new Interval(90);
        $fires = $every->fires(new DateTimeImmutable('2026-01-01T00:10:00Z'));

        self::assertSame(90, $every->minutes);
        self::assertSame(
            '2026-01-01T01:30:00+00:00',
            $every->next(Stopped::at('2026-01-01T01:29:59Z'))?->format(DATE_ATOM),
        );
        self::assertInstanceOf(DateTimeImmutable::class, $every->next());
        self::assertSame(
            '2026-01-01T03:00:00+00:00',
            $every->nextAfter(new DateTimeImmutable('2026-01-01T01:30:00Z'))?->format(DATE_ATOM),
        );
        self::assertSame('01:30', $fires->current()?->format('H:i'));
        $fires->next();
        self::assertSame([1, '03:00'], [$fires->key(), $fires->current()?->format('H:i')]);
        $fires->rewind();
        self::assertSame([0, '01:30'], [$fires->key(), $fires->current()?->format('H:i')]);
        self::assertNull($every->nextAfter(new DateTimeImmutable('9999-12-30T22:00:00Z')));
    }

    public function testAWindowSaysWhenItsStretchEnds(): void
    {
        $quiet = Quiet::parse('22:00-07:00', 'Europe/Amsterdam');
        $inside = new DateTimeImmutable('2026-01-01T23:00:00Z');

        self::assertSame(
            [1320, 420, 'Europe/Amsterdam', '22:00-07:00'],
            [$quiet->from, $quiet->to, $quiet->zone, (string) $quiet],
        );
        self::assertSame('2026-01-02T06:00:00+00:00', $quiet->ends($inside)?->format(DATE_ATOM));
        self::assertNull($quiet->ends(new DateTimeImmutable('2026-01-01T12:00:00Z')));
        self::assertTrue($quiet->holdsNow(Stopped::at('2026-01-01T23:00:00Z')));
        self::assertFalse($quiet->holdsNow(Stopped::at('2026-01-01T12:00:00Z')));
        self::assertNull($quiet->stretch(new DateTimeImmutable('9999-12-30T08:00:00Z')));
    }

    public function testAStretchMadeByHandHoldsFromItsStartToItsEnd(): void
    {
        $stretch = new Stretch(
            new DateTimeImmutable('2026-01-01T22:00:00Z'),
            new DateTimeImmutable('2026-01-02T07:00:00Z'),
        );

        self::assertSame(
            ['2026-01-01T22:00:00+00:00', '2026-01-02T07:00:00+00:00'],
            [$stretch->start->format(DATE_ATOM), $stretch->end->format(DATE_ATOM)],
        );
        self::assertSame(
            [false, true, true, false],
            array_map(
                static fn(string $at): bool => $stretch->holds(new DateTimeImmutable($at)),
                ['2026-01-01T21:59:59.999999Z', '2026-01-01T22:00:00Z', '2026-01-02T06:59:59Z', '2026-01-02T07:00:00Z'],
            ),
        );
    }

    public function testDaysAreMadeOfNumbersFromSunday(): void
    {
        $weekend = Days::of([6, 0]);

        self::assertSame(
            ['Sat-Sun', true, false, false],
            [(string) $weekend, $weekend->holds(0), $weekend->holds(1), $weekend->isEmpty()],
        );
        self::assertSame(
            ['Mon-Sun', '', true],
            [(string) Days::every(), (string) Days::none(), Days::none()->isEmpty()],
        );
        self::assertSame('Mon,Fri-Sun', (string) Days::parse('fri-mon'));
        foreach ([static fn(): Days => Days::of([7]), static fn(): bool => Days::every()->holds(-1)] as $call) {
            self::assertSame(ValueError::class, self::thrown($call)::class);
        }
    }

    public function testAPartIsMadeOfDaysAndMinutes(): void
    {
        $night = Part::between(Days::parse('Mon-Fri'), 1320, 420);
        $weekend = Part::whole(Days::parse('Sat-Sun'));

        self::assertSame(
            ['Mon-Fri 22:00-07:00', [1320, 420], 'Mon-Fri'],
            [(string) $night, $night->hours, (string) $night->days],
        );
        self::assertSame(['Sat-Sun', null], [(string) $weekend, $weekend->hours]);
        self::assertSame('Mon 09:00-17:00', (string) Part::parse(' Mon 09:00-17:00 '));

        $weekly = Weekly::of([$night, $weekend], 'Europe/Amsterdam');
        self::assertSame(['Mon-Fri 22:00-07:00; Sat-Sun', 'Europe/Amsterdam'], [(string) $weekly, $weekly->zone]);
        self::assertSame(['Mon-Fri 22:00-07:00', 'Sat-Sun'], array_map(strval(...), $weekly->parts));
        self::assertSame('2026-01-12T00:00:00+01:00', $weekly->ends(new DateTimeImmutable('2026-01-10T12:00:00+01:00'))
            ?->setTimezone(new DateTimeZone('Europe/Amsterdam'))->format(DATE_ATOM));
        self::assertNull($weekly->ends(new DateTimeImmutable('2026-01-12T12:00:00+01:00')));
        self::assertTrue($weekly->holdsNow(Stopped::at('2026-01-10T12:00:00Z')));
        self::assertFalse($weekly->holdsNow(Stopped::at('2026-01-12T12:00:00Z')));
        self::assertNull(Weekly::of([], 'UTC')->stretch(new DateTimeImmutable('2026-01-01T00:00:00Z')));
    }

    /** @return array<string, array{Closure(): mixed, Reason, ?Field}> */
    public static function refusals(): array
    {
        return [
            'a field past its bounds' => [
                static fn(): Cron => Cron::parse('* 24 * * *'),
                Reason::OutOfBounds,
                Field::Hour,
            ],
            'an expression of four fields' => [static fn(): Cron => Cron::parse('* * * *'), Reason::Fields, null],
            'a step after a single number' => [
                static fn(): Cron => Cron::parse('10/20 * * * *'),
                Reason::Step,
                Field::Minute,
            ],
            'a shortcut that names no time' => [static fn(): Cron => Cron::parse('@reboot'), Reason::Shortcut, null],
            'an interval of no minute' => [static fn(): Interval => new Interval(0), Reason::Interval, null],
            'an interval below none' => [static fn(): Interval => new Interval(-1), Reason::Interval, null],
            'an interval past a year' => [
                static fn(): Interval => new Interval(Interval::MOST_MINUTES + 1),
                Reason::Interval,
                null,
            ],
            'an interval past what the engine counts' => [
                static fn(): Interval => new Interval(PHP_INT_MAX),
                Reason::Interval,
                null,
            ],
            'days no month has' => [static fn(): Cron => Cron::parse('0 0 30 2 *'), Reason::Never, null],
            'a window that is none' => [static fn(): Quiet => Quiet::parse('22:00', 'UTC'), Reason::Window, null],
            'days that are none' => [static fn(): Days => Days::parse('Mon-Funday'), Reason::Days, null],
            'a part on no day' => [static fn(): Part => Part::whole(Days::none()), Reason::Days, null],
            'a part past the day' => [static fn(): Part => Part::between(Days::every(), -1, 3), Reason::Time, null],
            'a part of no width' => [static fn(): Part => Part::between(Days::every(), 3, 3), Reason::NoWidth, null],
            'a week always quiet' => [
                static fn(): Weekly => Weekly::of([Part::whole(Days::every())], 'UTC'),
                Reason::Always,
                null,
            ],
            'a text too long' => [
                static fn(): Weekly => Weekly::parse(str_repeat(' ', Cron::MOST_BYTES) . 'Mon', 'UTC'),
                Reason::TooLong,
                null,
            ],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('refusals')]
    public function testARefusalHoldsItsReasonAndItsField(Closure $call, Reason $reason, ?Field $field): void
    {
        $refused = self::thrown($call);

        self::assertInstanceOf(ScheduleError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [$reason, $reason, $reason->value, $field],
            [$refused->reason, $refused->reason(), $refused->kind(), $refused->field],
        );
        $said = $refused->said();
        // A text too long is refused in the words every reader shares.
        $id = $reason === Reason::TooLong ? 'said.refused.text_too_long' : 'schedule.kind.' . $reason->value;
        self::assertSame($id, $said['id'] ?? null);
        self::assertSame(
            $field === null ? null : ['id' => 'schedule.field.' . $field->value, 'arguments' => []],
            $said['arguments']['field'] ?? null,
        );
    }

    public function testARefusalExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0020', 422, 'No schedule', 'Try another.', 'https://acme.example/errors');
        $explained = [];
        $calls = [static fn(): Cron => Cron::parse('0 0 30 2 *'), static fn(): Quiet => Quiet::parse('7', 'UTC')];
        foreach ($calls as $call) {
            $refused = self::thrown($call);
            self::assertInstanceOf(Explain::class, $refused);
            $problem = $refused->explain($code);
            $explained[] = [$problem->code->code, $problem->what, $problem->means, $problem->detail()];
        }

        self::assertSame(
            [
                [
                    'ACME_E0020',
                    'The schedule never fires.',
                    'Nothing runs at the times it was meant to name.',
                    'the expression names only days its months never have',
                ],
                [
                    'ACME_E0020',
                    'The quiet hours cannot be read.',
                    'Nothing is held back for quiet hours.',
                    'the window is not two times of day joined by -',
                ],
            ],
            $explained,
        );
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function misgiven(): array
    {
        $cron = Cron::parse('@hourly');
        $quiet = Quiet::parse('22:00-07:00', 'UTC');

        return [
            'a zone no database names' => [
                static fn(): Schedule => new Schedule($cron, 'Mars/Olympus'),
                ValueError::class,
                'the time zone database names no such zone',
            ],
            'a window in no zone' => [
                static fn(): Quiet => Quiet::parse('22:00-07:00', ''),
                ValueError::class,
                'the time zone database names no such zone',
            ],
            'a weekly window in no zone' => [
                static fn(): Weekly => Weekly::parse('Mon', 'Mars/Olympus'),
                ValueError::class,
                'the time zone database names no such zone',
            ],
            'a wall clock of no zone' => [
                static fn(): Wall => Schedule::wallOf('Mars/Olympus', new DateTimeImmutable()),
                ValueError::class,
                'the time zone database names no such zone',
            ],
            'a part that is no part' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Weekly => Weekly::of(['Mon'], 'UTC'),
                TypeError::class,
                'a part is a Lunarlight\\Schedule\\Part',
            ],
            'an instant that is no date' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $quiet->holds('2026-01-01'),
                TypeError::class,
                'a DateTimeInterface was expected',
            ],
            'a clock that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Schedule($cron, 'UTC')->next(new stdClass()),
                TypeError::class,
                'a Lunarlight\\Clock\\Clock or a Psr\\Clock\\ClockInterface was expected',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $class
     */
    #[DataProvider('misgiven')]
    public function testWhatIsNoValueOfAParameterIsRefusedBeforeTheCrateIsAsked(
        Closure $call,
        string $class,
        string $message,
    ): void {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            Cron::class => Cron::parse('@hourly'),
            Quiet::class => Quiet::parse('22:00-07:00', 'UTC'),
            Part::class => Part::whole(Days::every()),
            Weekly::class => Weekly::of([], 'UTC'),
            Fires::class => new Schedule(Cron::parse('@hourly'), 'UTC')->fires(new DateTimeImmutable()),
        ];
        $scope = self::class;
        foreach ([...array_keys($made), Days::class, ScheduleError::class] as $class) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
        // What the crate makes only by reading one has no value to make: its constructor, which
        // only reflection reaches, refuses itself.
        foreach ($made as $class => $object) {
            $refused = self::thrown(static fn(): mixed => new ReflectionMethod($class, '__construct')->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** @param Closure(): mixed $call */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        throw new RuntimeException('it was not refused');
    }
}
