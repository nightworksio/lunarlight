<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use LogicException;
use Lunarlight\Ical\Alarm;
use Lunarlight\Ical\Alarms;
use Lunarlight\Ical\BusyType;
use Lunarlight\Ical\ByDay;
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\Duration;
use Lunarlight\Ical\Event;
use Lunarlight\Ical\Expansion;
use Lunarlight\Ical\Form;
use Lunarlight\Ical\FreeBusy;
use Lunarlight\Ical\Frequency;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Period;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Range;
use Lunarlight\Ical\Reason;
use Lunarlight\Ical\Related;
use Lunarlight\Ical\Rule;
use Lunarlight\Ical\Status;
use Lunarlight\Ical\Text;
use Lunarlight\Ical\Transparency;
use Lunarlight\Ical\Trigger;
use Lunarlight\Ical\Weekday;
use Lunarlight\Ical\When;
use Lunarlight\Ical\Window;
use Lunarlight\Problem\Code;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's ical classes beyond what the vectors ask: the constants, a zone read from the
 * database or from a lookup, what each part of a rule and an alarm is, and what is refused.
 */
final class IcalClassesTest extends TestCase
{
    private const string PRODUCT = '-//Example//Test//EN';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('ical');
        $own = new Limits();
        self::assertSame(
            [
                $crate['MOST_BYTES'], $crate['MOST_LINE_BYTES'], $crate['MOST_COMPONENTS'],
                $crate['MOST_PROPERTIES'], $crate['MOST_PARAMS'], $crate['MOST_DEPTH'],
            ],
            [
                Limits::MOST_BYTES, Limits::MOST_LINE_BYTES, Limits::MOST_COMPONENTS,
                Limits::MOST_PROPERTIES, Limits::MOST_PARAMS, Limits::MOST_DEPTH,
            ],
        );
        self::assertSame(
            [
                Limits::MOST_BYTES, Limits::MOST_LINE_BYTES, Limits::MOST_COMPONENTS,
                Limits::MOST_PROPERTIES, Limits::MOST_PARAMS, Limits::MOST_DEPTH,
            ],
            self::most($own),
        );
        $set = $own->bytes(1)->lineBytes(2)->components(3)->properties(4)->params(5)->depth(6);
        self::assertSame([1, 2, 3, 4, 5, 6], self::most($set));
        self::assertSame($crate['MOST_OCCURRENCES'], Expansion::MOST_OCCURRENCES);
        self::assertSame($crate['MOST_FIRINGS'], Alarms::MOST_FIRINGS);
        self::assertSame($crate['MOST_FIRINGS_TRIED'], Alarms::MOST_FIRINGS_TRIED);
        self::assertSame($crate['MOST_LINE_OCTETS'], Text::MOST_LINE_OCTETS);
        self::assertSame($crate['MOST_VALUES_OF_A_PROPERTY'], Text::MOST_VALUES_OF_A_PROPERTY);
        self::assertIsArray($crate['KINDS']);
        self::assertSame(array_column($crate['KINDS'], 0), array_column(Reason::cases(), 'value'));
    }

    public function testAnEventIsWrittenReadAndExpandedOnItsZonesClock(): void
    {
        $event = new Event('standup@acme.example', new DateTimeImmutable('2026-03-01T00:00:00Z'))
            ->withStart(When::zoned(2026, 3, 27, 9, 0, 0, 'Europe/Amsterdam'))
            ->withDuration(new Duration(false, 0, 900))
            ->withSummary('Stand-up; bring coffee')
            ->withRule(new Rule('FREQ=DAILY;COUNT=4'));
        $file = new Calendar(self::PRODUCT)->withEvent($event)->withTimeZones()->write();
        self::assertStringContainsString("SUMMARY:Stand-up\\; bring coffee\r\n", $file);
        $window = new Window(new DateTimeImmutable('2026-03-27'), new DateTimeImmutable('2026-04-01'));
        $expansion = Calendar::read($file)->occurrences($window);
        self::assertFalse($expansion->cutShort);
        // Nine o'clock stays nine o'clock where the clocks change on the 29th.
        self::assertSame(
            ['08:00', '08:00', '07:00', '07:00'],
            array_map(static fn($each): string => $each->starts->format('H:i'), $expansion->occurrences()),
        );
        [$first] = $expansion->occurrences();
        self::assertSame([9, 'Europe/Amsterdam'], [$first->start->hour, $first->start->zone()]);
        self::assertSame('08:15', $first->ends->format('H:i'));
        self::assertSame('2026-03-27', $window->from->format('Y-m-d'));
        self::assertSame('2026-04-01', $window->until->format('Y-m-d'));
    }

    public function testAZoneIsReadFromTheLookupWhereOneIsHandedOver(): void
    {
        $calendar = new Calendar(self::PRODUCT)->withEvent(self::event(
            When::zoned(2026, 7, 1, 9, 0, 0, 'W. Europe Standard Time'),
        ));
        $window = new Window(new DateTimeImmutable('2026-07-01'), new DateTimeImmutable('2026-07-02'));
        $zones = static fn(string $name): ?string => ['W. Europe Standard Time' => 'Europe/Berlin'][$name] ?? null;
        [$found] = $calendar->occurrences($window, $zones)->occurrences();
        self::assertSame('07:00', $found->starts->format('H:i'));
        self::assertStringContainsString("BEGIN:VTIMEZONE\r\n", $calendar->withTimeZones($zones)->write());
        $passed = $calendar->occurrences($window);
        self::assertSame([], $passed->occurrences());
        $unknown = Printing::thrown(static fn(): mixed => $passed->strict());
        self::assertInstanceOf(IcalError::class, $unknown);
        self::assertSame(Reason::Zone, $unknown->reason);
    }

    public function testAnEventThatCannotBeReadHidesNoOtherAndItsTimeIsNotCalledFree(): void
    {
        $file = implode("\r\n", [
            'BEGIN:VCALENDAR', 'BEGIN:VEVENT', 'UID:bad', 'DTSTART:tomorrow', 'END:VEVENT', 'BEGIN:VEVENT', 'UID:read',
            'DTSTART:20260701T090000Z', 'DTEND:20260701T100000Z', 'END:VEVENT', 'END:VCALENDAR', '',
        ]);
        $calendar = Calendar::read($file);
        $window = new Window(new DateTimeImmutable('2026-07-01'), new DateTimeImmutable('2026-07-02'));
        $events = $calendar->events();
        self::assertSame(['read'], array_map(static fn(Event $event): ?string => $event->uid(), $events->events()));
        $busy = $calendar->busy($window);
        self::assertCount(1, $busy->atLeast());
        foreach ([$events, $calendar->occurrences($window), $calendar->alarms($window), $busy] as $answer) {
            [$why] = $answer->unread;
            self::assertSame([Reason::Value, 4], [$why->reason, $why->fileLine]);
            self::assertSame('line 4: a value cannot be read or written as its type', $why->getMessage());
        }
        foreach ([$events->strict(...), $busy->periods(...)] as $asked) {
            $refused = Printing::thrown(static fn(): mixed => $asked());
            self::assertInstanceOf(IcalError::class, $refused);
            self::assertSame([Reason::Value, 4], [$refused->reason, $refused->fileLine]);
        }
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function lookups(): array
    {
        return [
            'no callable' => [
                static fn(): mixed => 'no such function',
                TypeError::class,
                'a lookup of zones is a callable that is handed a name',
            ],
            'an answer that is no name' => [
                static fn(): mixed => static fn(): int => 1,
                TypeError::class,
                'a lookup of zones answers null or a string',
            ],
            'one that throws' => [
                static fn(): mixed => static fn(): never => throw new LogicException('no database'),
                LogicException::class,
                'no database',
            ],
        ];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('lookups')]
    public function testWhatALookupFailsWithIsThrown(Closure $zones, string $class, string $said): void
    {
        $calendar = new Calendar(self::PRODUCT)->withEvent(self::event(
            When::zoned(2026, 7, 1, 9, 0, 0, 'Europe/Berlin'),
        ));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $refused = Printing::thrown(static fn(): mixed => $calendar->withTimeZones($zones()));
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }

    public function testEachPartOfARuleIsRead(): void
    {
        $rule = new Rule(
            'FREQ=YEARLY;INTERVAL=2;UNTIL=20301231;BYSECOND=5;BYMINUTE=4;BYHOUR=3;BYDAY=MO,-1FR;BYMONTHDAY=-2;'
                . 'BYYEARDAY=100;BYMONTH=6;BYSETPOS=-1;WKST=SU',
        );
        self::assertSame([Frequency::Yearly, 2, null], [$rule->frequency, $rule->interval, $rule->count]);
        self::assertSame([Form::Date, 2030], [$rule->until?->form, $rule->until?->year]);
        self::assertSame(Weekday::Sunday, $rule->weekStart);
        self::assertSame(['MO', '-1FR'], array_map(strval(...), $rule->days()));
        self::assertSame(
            [[Weekday::Monday, null], [Weekday::Friday, -1]],
            array_map(static fn(ByDay $day): array => [$day->weekday, $day->ordinal], $rule->days()),
        );
        self::assertSame(
            [[5], [4], [3], [-2], [100], [], [6], [-1]],
            [
                $rule->seconds(), $rule->minutes(), $rule->hours(), $rule->monthDays(), $rule->yearDays(),
                $rule->weeks(), $rule->months(), $rule->positions(),
            ],
        );
        self::assertSame([-2, 1], new Rule('FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=1,-2')->positions());
        self::assertSame([10, [20]], [
            new Rule('FREQ=DAILY;COUNT=10')->count,
            new Rule('FREQ=YEARLY;BYWEEKNO=20')->weeks(),
        ]);
    }

    public function testEachFrequencyAndEachDayOfTheWeekIsRead(): void
    {
        self::assertSame(Frequency::cases(), array_map(
            static fn(Frequency $each): Frequency => new Rule("FREQ={$each->value}")->frequency,
            Frequency::cases(),
        ));
        $week = new Rule('FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR,SA,SU');
        self::assertSame(
            Weekday::cases(),
            array_map(static fn(ByDay $day): Weekday => $day->weekday, $week->days()),
        );
    }

    public function testALengthIsReadInItsParts(): void
    {
        $length = Duration::parse('-P1DT2H');
        self::assertSame([true, 1, 7200], [$length?->negative, $length?->days, $length?->seconds]);
        $ahead = Duration::parse('P3D');
        self::assertSame([false, 3, 0], [$ahead?->negative, $ahead?->days, $ahead?->seconds]);
        self::assertNull(Duration::parse('P'));
    }

    /** An event that replaces one time of its series says which, and whether the later ones follow it. */
    public function testAnEventReplacesOneTimeOrThatAndTheFuture(): void
    {
        $event = self::event(When::date(2026, 7, 1));
        self::assertNull($event->range);
        self::assertSame(
            [Range::This, Range::This, Range::ThisAndFuture],
            [
                $event->withRecurrenceId(When::date(2026, 7, 1))->range,
                $event->withRecurrenceId(When::date(2026, 7, 1), Range::This)->range,
                $event->withRecurrenceId(When::date(2026, 7, 1), Range::ThisAndFuture)->range,
            ],
        );
    }

    /** What was read says the line its `BEGIN` is on, and what was made has none. */
    public function testEachComponentSaysTheLineItWasReadFrom(): void
    {
        $length = new Duration(true, 0, 60);
        $made = self::event(When::date(2026, 7, 1))->withAlarm(
            new Alarm('DISPLAY', Trigger::relative($length, Related::End))->withDescription('Soon'),
        );
        $answer = new FreeBusy('1@x', new DateTimeImmutable('2026-01-01'))->withComponent(new Component('X-NOTE'));
        self::assertSame([null, null, null], [$made->line, $made->alarms()[0]->line, $answer->line]);
        self::assertSame(Related::End, $made->alarms()[0]->trigger->related);
        $file = new Calendar(self::PRODUCT)->withEvent($made)->withFreeBusy($answer)->write();
        $begins = array_keys(array_filter(
            explode("\r\n", $file),
            static fn(string $line): bool => str_starts_with($line, 'BEGIN:'),
        ));
        $read = Calendar::read($file);
        [$event, $free] = [$read->events()->strict()[0], $read->freeBusy()[0]];
        self::assertSame(
            [$event->line, $event->alarms()[0]->line, $free->line, $free->components()[0]->line],
            array_map(static fn(int $at): int => $at + 1, \array_slice($begins, 1)),
        );
    }

    public function testAnAlarmFiresAndSaysWhatItIs(): void
    {
        $alarm = new Alarm('display', Trigger::relative(new Duration(true, 0, 900)))
            ->withRepeat(1, new Duration(false, 0, 300))
            ->withDescription('Soon');
        self::assertSame(['DISPLAY', 1, 'PT5M'], [$alarm->action(), $alarm->repeat, (string) $alarm->every]);
        self::assertSame(
            ['-PT15M', Related::Start, null],
            [(string) $alarm->trigger->offset, $alarm->trigger->related, $alarm->trigger->moment],
        );
        $at = Trigger::at(new DateTimeImmutable('2026-07-01T06:00:00Z'));
        self::assertSame([null, null, '06:00'], [$at->offset, $at->related, $at->moment?->format('H:i')]);
        $start = When::utc(new DateTimeImmutable('2026-07-01T09:00:00Z'));
        $calendar = new Calendar(self::PRODUCT)->withEvent(self::event($start)->withAlarm($alarm));
        $window = new Window(new DateTimeImmutable('2026-07-01'), new DateTimeImmutable('2026-07-02'));
        $alarms = $calendar->alarms($window);
        self::assertFalse($alarms->cutShort);
        [$first, $again] = $alarms->fired();
        self::assertSame(['08:45', 0, 0], [$first->at->format('H:i'), $first->index, $first->repeat]);
        self::assertSame(['08:50', 1], [$again->at->format('H:i'), $again->repeat]);
        self::assertSame('Soon', $first->alarm()->description());
        self::assertSame(9, $first->occurrence()?->start->hour);
    }

    public function testTheTimeEventsTakeIsAnsweredAsFreeBusy(): void
    {
        $taken = self::event(When::utc(new DateTimeImmutable('2026-07-01T09:00:00Z')))
            ->withEnd(When::utc(new DateTimeImmutable('2026-07-01T10:00:00Z')));
        $calendar = new Calendar(self::PRODUCT)
            ->withEvent($taken->withStatus(Status::Tentative))
            ->withEvent($taken->withTransparency(Transparency::Transparent));
        $busy = $calendar->busy(new Window(new DateTimeImmutable('2026-07-01'), new DateTimeImmutable('2026-07-02')));
        self::assertFalse($busy->cutShort);
        [$period] = $busy->periods();
        self::assertCount(1, $busy->periods());
        self::assertSame(
            [BusyType::BusyTentative, '09:00', '10:00'],
            [$period->kind, $period->from->format('H:i'), $period->until->format('H:i')],
        );
        $answer = new FreeBusy('1@acme.example', new DateTimeImmutable('2026-07-01'))->withPeriod($period);
        [$read] = Calendar::read(new Calendar(self::PRODUCT)->withFreeBusy($answer)->write())->freeBusy();
        self::assertSame(BusyType::BusyTentative, $read->periods()[0]->kind);
        self::assertSame('1@acme.example', FreeBusy::read($answer->toComponent())->uid());
    }

    public function testAPropertyIsFoundByItsNameInAnyCase(): void
    {
        $property = Property::texts('categories', ['a,b', 'c'])->withParam('language', ['nl']);
        self::assertSame(['CATEGORIES', 'a\,b,c'], [$property->name, $property->value()]);
        self::assertSame(['a,b', 'c'], $property->asTexts());
        self::assertSame('nl', $property->param('LANGUAGE')?->value());
        self::assertNull($property->param('x'));
        self::assertSame('a, b', Property::text('X-NOTE', 'a, b')->asText());
        $component = new Component('vtodo')->withProperty($property)->withProperty($property);
        self::assertSame(['VTODO', null], [$component->name, $component->line]);
        self::assertSame('CATEGORIES', $component->find('Categories')?->name);
        self::assertCount(2, $component->findAll('categories'));
        self::assertNull($component->find('SUMMARY'));
        $written = new Calendar(self::PRODUCT)->withComponent($component)->write();
        $read = Calendar::read($written)->component();
        self::assertSame([4, 5], [$read->components()[0]->line, $read->components()[0]->properties()[0]->line]);
        // The bytes of the lines before the one each starts on, each with its end.
        $before = static fn(int $line): int => array_sum(array_map(
            static fn(string $each): int => \strlen($each) + 2,
            \array_slice(explode("\r\n", $written), 0, $line - 1),
        ));
        self::assertSame(
            [$before(4), $before(5), null, null],
            [
                $read->components()[0]->at,
                $read->components()[0]->properties()[0]->at,
                $component->at,
                $property->at,
            ],
        );
        self::assertSame('1@x', Event::read(self::event(When::date(2026, 7, 1))->toComponent())->uid());
    }

    public function testARefusalSaysWhereAndNothingOfTheFile(): void
    {
        $file = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nn0t-a-line\r\nEND:VCALENDAR\r\n";
        $refused = Printing::thrown(static fn(): mixed => Calendar::read($file));
        self::assertInstanceOf(IcalError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [Reason::Syntax, Reason::Syntax, 'syntax', 30, 3, null],
            [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
                $refused->at,
                $refused->fileLine,
                $refused->most,
            ],
        );
        self::assertStringNotContainsString('n0t-a-line', $refused->getMessage());
        self::assertContains('ical.kind.syntax', Said::ids($refused->said()));
        self::assertStringNotContainsString('n0t-a-line', json_encode($refused->said(), JSON_THROW_ON_ERROR));
        $code = Code::declare('CAL-1', 422, 'No calendar', 'Send another file.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
        $large = Printing::thrown(static fn(): mixed => Calendar::readAll($file, new Limits()->bytes(9)));
        self::assertInstanceOf(IcalError::class, $large);
        self::assertSame(
            [Reason::TooLarge, null, null, 9],
            [$large->reason, $large->at, $large->fileLine, $large->most],
        );
    }

    public function testEachLimitAFileIsRefusedForIsTheOneItPassed(): void
    {
        $file = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nX-A;P=1;Q=2:v\r\n"
            . "BEGIN:VEVENT\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        $limits = new Limits();
        $passed = [
            [$limits->lineBytes(4), Reason::LineTooLong, 4],
            [$limits->components(1), Reason::TooManyComponents, 1],
            [$limits->properties(2), Reason::TooManyProperties, 2],
            [$limits->params(1), Reason::TooManyParams, 1],
        ];
        foreach ($passed as [$set, $reason, $most]) {
            $refused = Printing::thrown(static fn(): mixed => Calendar::readAll($file, $set));
            self::assertInstanceOf(IcalError::class, $refused);
            self::assertSame([$reason, $most], [$refused->reason, $refused->most]);
        }
    }

    public function testADateOrAPeriodAnEventHappensAtTooIsReadBack(): void
    {
        $day = When::date(2026, 7, 3);
        $period = Period::lasting(When::floating(2026, 7, 2, 9, 0), new Duration(false, 0, 3600));
        $event = self::event(When::date(2026, 7, 1))->withPeriod($period)->withRdate($day);
        [$during, $at] = $event->rdates();
        self::assertSame([2, 9], [$during->period?->start->day, $during->period?->start->hour]);
        self::assertSame([null, 3600], [$during->period?->end, $during->period?->duration?->seconds]);
        $ending = Period::ending(When::date(2026, 7, 2), When::date(2026, 7, 4));
        self::assertSame([4, null], [$ending->end?->day, $ending->duration]);
        self::assertNull($at->period);
        self::assertSame(3, $at->start->day);
        self::assertNull($day->zone());
    }

    public function testAComponentAnAlarmHoldsIsReadBack(): void
    {
        $alarm = new Alarm('display', Trigger::relative(new Duration(true, 0, 900)))
            ->withComponent(new Component('X-NOTE'));
        self::assertSame(
            ['X-NOTE'],
            array_map(static fn(Component $part): string => $part->name, $alarm->components()),
        );
    }

    public function testATimeAnEventDoesNotHappenAtIsReadBack(): void
    {
        $event = self::event(When::date(2026, 7, 1))->withExdate(When::date(2026, 7, 8));
        self::assertSame([8], array_map(static fn(When $at): int => $at->day, $event->exdates()));
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function impossible(): array
    {
        $now = new DateTimeImmutable('2026-01-01');

        return [
            'a day there is not' => [static fn(): mixed => When::date(2026, 2, 30), 'there is no such day'],
            'a month past a byte' => [static fn(): mixed => When::date(2026, 300, 1), 'there is no such day'],
            'an hour there is not' => [
                static fn(): mixed => When::floating(2026, 1, 1, 24, 0),
                'there is no such time of day',
            ],
            'a length below none' => [
                static fn(): mixed => new Duration(false, -1, 0),
                'the days of a length is a count from 0, not -1',
            ],
            'a zone there is not' => [
                static fn(): mixed => new Window($now, $now, 'Mars/Olympus'),
                'the time zone database names no such zone',
            ],
            'the zone of a component' => [
                static fn(): mixed => Component::timeZone('Mars/Olympus', 2026, 2026),
                'the time zone database names no such zone',
            ],
            'a limit below none' => [
                static fn(): mixed => new Limits()->depth(-1),
                'a limit is a count from 0, not -1',
            ],
        ];
    }

    #[DataProvider('impossible')]
    public function testWhatThereIsNotIsRefused(Closure $call, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([ValueError::class, $said], [$refused::class, $refused->getMessage()]);
    }

    public function testAYearFourDigitsCannotWriteIsRefused(): void
    {
        $refused = Printing::thrown(static fn(): mixed => Component::timeZone('UTC', 2026, 70_000));
        self::assertInstanceOf(IcalError::class, $refused);
        self::assertSame(Reason::Year, $refused->reason);
    }

    public function testARecurrenceItsReaderRefusesIsRefusedWhenWritten(): void
    {
        $unstarted = new Event('1@x', new DateTimeImmutable('2026-01-01T00:00:00Z'))
            ->withRule(new Rule('FREQ=DAILY;COUNT=3'));
        $mixed = self::event(When::date(2026, 7, 1))->withRdate(When::floating(2026, 7, 2, 9, 0));
        foreach ([$unstarted, $mixed] as $event) {
            $refused = Printing::thrown(static fn(): mixed => $event->toComponent());
            self::assertInstanceOf(IcalError::class, $refused);
            self::assertSame(
                [Reason::Recurrence, 'recurrence', null],
                [$refused->reason, $refused->kind(), $refused->fileLine],
            );
            $written = Printing::thrown(static fn(): mixed => new Calendar(self::PRODUCT)->withEvent($event));
            self::assertInstanceOf(IcalError::class, $written);
            self::assertSame(Reason::Recurrence, $written->reason);
        }
    }

    /** @return list<int> */
    private static function most(Limits $limits): array
    {
        return [
            $limits->mostBytes(), $limits->mostLineBytes(), $limits->mostComponents(),
            $limits->mostProperties(), $limits->mostParams(), $limits->mostDepth(),
        ];
    }

    /** An event that starts at `start`. */
    private static function event(When $start): Event
    {
        return new Event('1@x', new DateTimeImmutable('2026-01-01T00:00:00Z'))->withStart($start);
    }
}
