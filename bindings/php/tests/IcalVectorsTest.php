<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use Lunarlight\Ical\Alarm;
use Lunarlight\Ical\BusyPeriod;
use Lunarlight\Ical\BusyType;
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\Duration;
use Lunarlight\Ical\Event;
use Lunarlight\Ical\Firing;
use Lunarlight\Ical\Form;
use Lunarlight\Ical\FreeBusy;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Occurrence;
use Lunarlight\Ical\Param;
use Lunarlight\Ical\Period;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Range;
use Lunarlight\Ical\Rdate;
use Lunarlight\Ical\Related;
use Lunarlight\Ical\Rule;
use Lunarlight\Ical\Status;
use Lunarlight\Ical\Text;
use Lunarlight\Ical\Transparency;
use Lunarlight\Ical\Trigger;
use Lunarlight\Ical\When;
use Lunarlight\Ical\Window;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector under `vectors/ical/`, answered by the extension's classes. What each kind of case
 * holds is at the head of `crates/lunarlight-ical/tests/vectors.rs`.
 */
final class IcalVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ical';

    /** The kind of the vector being answered: the first directory of its case. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->kind = Vector::kindOf(self::COMPONENT, $path);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind) {
                'fold' => Text::fold($input->text('line')),
                'escape' => Text::escaped($input->text('text')),
                'unescape' => Text::unescaped($input->text('value')),
                'read' => array_map(
                    static fn(Calendar $calendar): array => self::component($calendar->component()),
                    self::calendars($input),
                ),
                'events' => self::events($input),
                'freebusy' => array_merge(...array_map(
                    static fn(Calendar $calendar): array => array_map(self::freeBusy(...), $calendar->freeBusy()),
                    self::calendars($input),
                )),
                'write' => self::written($input),
                'rule' => (string) new Rule($input->text('text')),
                'expand' => self::expanded($input),
                'alarm' => self::fired($input),
                'busy' => self::busy($input),
                'vtimezone' => self::zone($input),
                default => throw new RuntimeException("{$this->kind} is no kind of case ical answers"),
            }];
        } catch (IcalError $refused) {
            return self::refused($refused);
        }
    }

    /** @return array<string, mixed> an error as a vector writes one */
    private static function refused(IcalError $refused): array
    {
        $error = ['error' => $refused->kind()];

        return $refused->at === null
            ? $error
            : [...$error, 'at' => $refused->at, 'line' => $refused->fileLine];
    }

    /**
     * `$answer`, with why each event that is passed over cannot be read, where any cannot.
     *
     * @param array<string, mixed> $answer
     * @param list<IcalError> $unread
     *
     * @return array<string, mixed>
     */
    private static function withUnread(array $answer, array $unread): array
    {
        return $unread === [] ? $answer : [...$answer, 'unread' => array_map(self::refused(...), $unread)];
    }

    /** @return array<mixed> every event of the file, and why each other cannot be read, where any cannot */
    private static function events(Input $input): array
    {
        $strict = $input->any('strict') === true;
        [$all, $unread] = [[], []];
        foreach (self::calendars($input) as $calendar) {
            $events = $calendar->events();
            $read = $strict ? $events->strict() : $events->events();
            $all = [...$all, ...array_map(self::event(...), $read)];
            $unread = [...$unread, ...$events->unread];
        }

        return $unread === [] ? $all : self::withUnread(['events' => $all], $unread);
    }

    /** @return list<Calendar> the calendars of the vector's file, read within its limits */
    private static function calendars(Input $input): array
    {
        $base64 = $input->maybe('base64');
        $file = $base64 === null ? $input->text('text') : base64_decode($base64, true);
        self::assertIsString($file);
        $given = $input->object('limits');
        $limits = new Limits();
        foreach (
            [
                'bytes' => static fn(Limits $limits, int $most): Limits => $limits->bytes($most),
                'line_bytes' => static fn(Limits $limits, int $most): Limits => $limits->lineBytes($most),
                'components' => static fn(Limits $limits, int $most): Limits => $limits->components($most),
                'properties' => static fn(Limits $limits, int $most): Limits => $limits->properties($most),
                'params' => static fn(Limits $limits, int $most): Limits => $limits->params($most),
                'depth' => static fn(Limits $limits, int $most): Limits => $limits->depth($most),
            ] as $name => $set
        ) {
            $limits = $given->has($name) ? $set($limits, $given->number($name)) : $limits;
        }

        return Calendar::readAll($file, $limits);
    }

    /**
     * `parts` without those that are not there, or that list nothing.
     *
     * @param array<string, mixed> $parts
     *
     * @return array<string, mixed>
     */
    private static function present(array $parts): array
    {
        return array_filter($parts, static fn(mixed $part): bool => $part !== null && $part !== []);
    }

    /** @return array<string, string> a time as the vectors write one */
    private static function time(When $when): array
    {
        $date = \sprintf('%04d-%02d-%02d', $when->year, $when->month, $when->day);
        $wall = \sprintf('%sT%02d:%02d:%02d', $date, $when->hour, $when->minute, $when->second);

        return match ($when->form) {
            Form::Date => ['date' => $date],
            Form::Floating => ['floating' => $wall],
            Form::Utc => ['utc' => "{$wall}Z"],
            Form::Zoned => ['zoned' => $wall, 'zone' => (string) $when->zone()],
        };
    }

    /** @return array<string, string>|null a time as the vectors write one, where there is one */
    private static function maybeTime(?When $when): ?array
    {
        return $when === null ? null : self::time($when);
    }

    /** An instant as the vectors write one: a part of a second to its last digit that is not zero. */
    private static function instant(?DateTimeInterface $at): ?string
    {
        if ($at === null) {
            return null;
        }
        $at = DateTimeImmutable::createFromInterface($at)->setTimezone(new DateTimeZone('UTC'));

        return $at->format('Y-m-d\TH:i:s') . rtrim(rtrim($at->format('.u'), '0'), '.') . 'Z';
    }

    /** @return array<string, mixed> */
    private static function property(Property $property): array
    {
        return self::present([
            'name' => $property->name,
            'params' => array_map(
                static fn(Param $param): array => ['name' => $param->name, 'values' => $param->values()],
                $property->params(),
            ),
            'value' => $property->value(),
        ]);
    }

    /** @return array<string, mixed> */
    private static function component(Component $component): array
    {
        return [
            'name' => $component->name,
            'properties' => array_map(self::property(...), $component->properties()),
            'components' => array_map(self::component(...), $component->components()),
        ];
    }

    /** @return array<string, mixed> */
    private static function event(Event $event): array
    {
        return self::present([
            'uid' => $event->uid(),
            'stamp' => self::instant($event->stamp),
            'sequence' => $event->sequence,
            'start' => self::maybeTime($event->start),
            'end' => self::maybeTime($event->end),
            'duration' => $event->duration?->__toString(),
            'summary' => $event->summary(),
            'description' => $event->description(),
            'location' => $event->location(),
            'url' => $event->url(),
            'status' => self::word($event->status?->value),
            'transparency' => self::word($event->transparency?->value),
            'rules' => array_map(strval(...), $event->rules()),
            'rdates' => array_map(self::rdate(...), $event->rdates()),
            'exdates' => array_map(self::time(...), $event->exdates()),
            'recurrence_id' => self::maybeTime($event->recurrenceId),
            'range' => $event->range === Range::ThisAndFuture ? 'this_and_future' : null,
            'extra' => array_map(self::property(...), $event->extra()),
            'alarms' => array_map(self::alarm(...), $event->alarms()),
            'components' => array_map(self::component(...), $event->components()),
        ]);
    }

    /** RFC 5545's `word` as the vectors write it, in lower case. */
    private static function word(?string $word): ?string
    {
        return $word === null ? null : strtolower($word);
    }

    /** @return array<string, mixed> */
    private static function rdate(Rdate $rdate): array
    {
        if ($rdate->period === null) {
            return self::time($rdate->start);
        }

        return ['period' => self::present([
            'start' => self::time($rdate->period->start),
            'end' => self::maybeTime($rdate->period->end),
            'duration' => $rdate->period->duration?->__toString(),
        ])];
    }

    /** @return array<string, mixed> */
    private static function alarm(Alarm $alarm): array
    {
        return self::present([
            'action' => strtolower($alarm->action()),
            'trigger' => self::present([
                'at' => self::instant($alarm->trigger->moment),
                'offset' => $alarm->trigger->offset?->__toString(),
                'related' => $alarm->trigger->related === Related::End ? 'end' : null,
            ]),
            'repeat' => $alarm->repeat,
            'duration' => $alarm->every?->__toString(),
            'summary' => $alarm->summary(),
            'description' => $alarm->description(),
            'extra' => array_map(self::property(...), $alarm->extra()),
            'components' => array_map(self::component(...), $alarm->components()),
        ]);
    }

    /** @return array<string, mixed> */
    private static function stretch(BusyPeriod $period): array
    {
        return [
            'type' => strtolower($period->kind->value),
            'from' => self::nanosecond($period->fromNanoseconds) ?? self::instant($period->from),
            'until' => self::nanosecond($period->untilNanoseconds) ?? self::instant($period->until),
        ];
    }

    /** The instant `nanoseconds` from 1970 names, as the vectors write one, or nothing for none. */
    private static function nanosecond(?int $nanoseconds): ?string
    {
        if ($nanoseconds === null) {
            return null;
        }
        $part = (($nanoseconds % 1_000_000_000) + 1_000_000_000) % 1_000_000_000;
        $second = intdiv($nanoseconds - $part, 1_000_000_000);
        $written = rtrim(str_pad((string) $part, 9, '0', STR_PAD_LEFT), '0');

        return gmdate('Y-m-d\TH:i:s', $second) . ($written === '' ? '' : ".{$written}") . 'Z';
    }

    /** @return array<string, mixed> */
    private static function freeBusy(FreeBusy $answer): array
    {
        return self::present([
            'uid' => $answer->uid(),
            'stamp' => self::instant($answer->stamp),
            'start' => self::instant($answer->start),
            'end' => self::instant($answer->end),
            'periods' => array_map(self::stretch(...), $answer->periods()),
            'extra' => array_map(self::property(...), $answer->extra()),
            'components' => array_map(self::component(...), $answer->components()),
        ]);
    }

    /** The window a case asks about. */
    private static function window(Input $input): Window
    {
        return new Window(
            self::bound($input->text('from')),
            self::bound($input->text('until')),
            $input->maybe('floating'),
        );
    }

    /**
     * A bound of a window as `written` names it: a date, or where it is written to a part of a
     * microsecond, which a date does not hold, its nanoseconds from 1970.
     */
    private static function bound(string $written): DateTimeImmutable|int
    {
        if (preg_match('/^(.*:\d{2})\.(\d{7,9})([Zz]|[+-]\d{2}:\d{2})$/', $written, $found) !== 1) {
            return new DateTimeImmutable($written);
        }
        $second = new DateTimeImmutable($found[1] . $found[3])->getTimestamp();

        return $second * 1_000_000_000 + (int) str_pad($found[2], 9, '0');
    }

    /** @return Closure(string): ?string a lookup that knows the zones the case lists, and no other */
    private static function zones(Input $input): Closure
    {
        $zones = $input->texts('zones');

        return static fn(string $name): ?string => \in_array($name, $zones, true) ? $name : null;
    }

    /**
     * Each of `found` as `written` writes it, under `name`, or how many there are with the first and
     * the last, where the case asks for a tally.
     *
     * @template T
     *
     * @param list<T> $found
     * @param Closure(T): array<string, mixed> $written
     *
     * @return array<string, mixed>
     */
    private static function listed(Input $input, string $name, array $found, Closure $written, bool $cut): array
    {
        $all = array_map($written, $found);

        return $input->any('tally') === true
            ? ['count' => \count($all), 'first' => $all[0], 'last' => $all[\count($all) - 1], 'cut_short' => $cut]
            : [$name => $all, 'cut_short' => $cut];
    }

    /** @return array<string, mixed> */
    private static function expanded(Input $input): array
    {
        $calendar = Calendar::read($input->text('text'));
        $answered = $calendar->occurrences(self::window($input), self::zones($input));
        $expansion = $input->any('strict') === true ? $answered->strict() : $answered;

        $listed = self::listed(
            $input,
            'occurrences',
            $expansion->occurrences(),
            static fn(Occurrence $occurrence): array => self::present([
                'start' => self::time($occurrence->start),
                'end' => self::time($occurrence->end),
                'recurrence_id' => self::maybeTime($occurrence->recurrenceId),
                'summary' => $occurrence->event()->summary(),
            ]),
            $expansion->cutShort,
        );

        return self::withUnread($listed, $expansion->unread);
    }

    /** @return array<string, mixed> */
    private static function fired(Input $input): array
    {
        $answered = Calendar::read($input->text('text'))->alarms(self::window($input), self::zones($input));
        $alarms = $input->any('strict') === true ? $answered->strict() : $answered;

        $listed = self::listed(
            $input,
            'fired',
            $alarms->fired(),
            static fn(Firing $firing): array => self::present([
                'at' => self::instant($firing->at),
                'alarm' => $firing->index,
                'repeat' => $firing->repeat,
                'start' => self::maybeTime($firing->occurrence()?->start),
                'summary' => $firing->event()->summary(),
            ]),
            $alarms->cutShort,
        );

        return self::withUnread($listed, $alarms->unread);
    }

    /** @return array<string, mixed> */
    private static function busy(Input $input): array
    {
        $busy = Calendar::read($input->text('text'))->busy(self::window($input), self::zones($input));

        $periods = $input->any('strict') === true ? $busy->periods() : $busy->atLeast();
        $answer = ['periods' => array_map(self::stretch(...), $periods), 'cut_short' => $busy->cutShort];

        return self::withUnread($answer, $busy->unread);
    }

    /** A calendar holding the zone's `VTIMEZONE` for the years given. */
    private static function zone(Input $input): string
    {
        [$first, $last] = $input->list('years');
        self::assertIsInt($first);
        self::assertIsInt($last);
        $zone = Component::timeZone($input->text('zone'), $first, $last);

        return new Calendar('-//Example//Test//EN')->withComponent($zone)->write();
    }

    /** The file a calendar to write is written as. */
    private static function written(Input $input): string
    {
        $calendar = new Calendar($input->text('product'));
        foreach ($input->objects('properties') as $property) {
            $calendar = $calendar->withProperty(self::madeProperty($property));
        }
        foreach ($input->objects('events') as $event) {
            $calendar = $calendar->withEvent(self::madeEvent($event));
        }
        foreach ($input->objects('free_busy') as $answer) {
            $calendar = $calendar->withFreeBusy(self::madeFreeBusy($answer));
        }
        foreach ($input->objects('components') as $component) {
            $calendar = $calendar->withComponent(self::madeComponent($component));
        }
        if ($input->has('zones')) {
            $calendar = $calendar->withTimeZones(self::zones($input));
        }

        return $calendar->write();
    }

    /** A time the vector writes in one of its four forms. */
    private static function madeTime(Input $input): When
    {
        if ($input->has('utc')) {
            return When::utc(new DateTimeImmutable($input->text('utc')));
        }
        $form = array_find(['date', 'floating', 'zoned'], $input->has(...));
        $found = preg_match(
            '/\A(-?\d+)-(\d\d)-(\d\d)(?:T(\d\d):(\d\d):(\d\d))?\z/',
            $input->text((string) $form),
            $match,
        );
        self::assertSame(1, $found);
        [$year, $month, $day] = [(int) $match[1], (int) $match[2], (int) $match[3]];
        [$hour, $minute, $second] = [(int) ($match[4] ?? 0), (int) ($match[5] ?? 0), (int) ($match[6] ?? 0)];

        return match ($form) {
            'date' => When::date($year, $month, $day),
            'floating' => When::floating($year, $month, $day, $hour, $minute, $second),
            default => When::zoned($year, $month, $day, $hour, $minute, $second, $input->text('zone')),
        };
    }

    /** A length the vector writes. */
    private static function madeDuration(string $text): Duration
    {
        return Duration::parse($text) ?? throw new RuntimeException("{$text} is no length");
    }

    private static function madeProperty(Input $input): Property
    {
        $name = $input->text('name');
        $property = match (true) {
            $input->has('text') => Property::text($name, $input->text('text')),
            $input->has('texts') => Property::texts($name, $input->texts('texts')),
            default => Property::raw($name, $input->text('raw')),
        };
        foreach ($input->objects('params') as $param) {
            $property = $property->withParam($param->text('name'), $param->texts('values'));
        }

        return $property;
    }

    private static function madeComponent(Input $input): Component
    {
        $component = new Component($input->text('name'));
        foreach ($input->objects('properties') as $property) {
            $component = $component->withProperty(self::madeProperty($property));
        }
        foreach ($input->objects('components') as $inner) {
            $component = $component->withComponent(self::madeComponent($inner));
        }

        return $component;
    }

    private static function madeEvent(Input $input): Event
    {
        $event = new Event($input->text('uid'), new DateTimeImmutable($input->text('stamp')));
        $event = $input->has('sequence') ? $event->withSequence($input->number('sequence')) : $event;
        $event = $input->has('start') ? $event->withStart(self::madeTime($input->object('start'))) : $event;
        $event = $input->has('end') ? $event->withEnd(self::madeTime($input->object('end'))) : $event;
        $event = $input->has('duration')
            ? $event->withDuration(self::madeDuration($input->text('duration')))
            : $event;
        $event = $input->has('summary') ? $event->withSummary($input->text('summary')) : $event;
        $event = $input->has('description') ? $event->withDescription($input->text('description')) : $event;
        $event = $input->has('location') ? $event->withLocation($input->text('location')) : $event;
        $event = $input->has('url') ? $event->withUrl($input->text('url')) : $event;
        $event = $input->has('status')
            ? $event->withStatus(Status::from(strtoupper($input->text('status'))))
            : $event;
        $event = $input->has('transparency')
            ? $event->withTransparency(Transparency::from(strtoupper($input->text('transparency'))))
            : $event;
        foreach ($input->texts('rules') as $rule) {
            $event = $event->withRule(new Rule($rule));
        }
        foreach ($input->objects('rdates') as $rdate) {
            $event = $rdate->has('period')
                ? $event->withPeriod(self::madePeriod($rdate->object('period')))
                : $event->withRdate(self::madeTime($rdate));
        }
        foreach ($input->objects('exdates') as $exdate) {
            $event = $event->withExdate(self::madeTime($exdate));
        }
        if ($input->has('recurrence_id')) {
            $range = $input->maybe('range') === 'this_and_future' ? Range::ThisAndFuture : Range::This;
            $event = $event->withRecurrenceId(self::madeTime($input->object('recurrence_id')), $range);
        }
        foreach ($input->objects('extra') as $property) {
            $event = $event->withProperty(self::madeProperty($property));
        }
        foreach ($input->objects('alarms') as $alarm) {
            $event = $event->withAlarm(self::madeAlarm($alarm));
        }
        foreach ($input->objects('components') as $component) {
            $event = $event->withComponent(self::madeComponent($component));
        }

        return $event;
    }

    private static function madePeriod(Input $input): Period
    {
        $start = self::madeTime($input->object('start'));

        return $input->has('duration')
            ? Period::lasting($start, self::madeDuration($input->text('duration')))
            : Period::ending($start, self::madeTime($input->object('end')));
    }

    private static function madeAlarm(Input $input): Alarm
    {
        $trigger = $input->object('trigger');
        $alarm = new Alarm($input->text('action'), $trigger->has('at')
            ? Trigger::at(new DateTimeImmutable($trigger->text('at')))
            : Trigger::relative(
                self::madeDuration($trigger->text('offset')),
                $trigger->maybe('related') === 'end' ? Related::End : Related::Start,
            ));
        $alarm = $input->has('repeat')
            ? $alarm->withRepeat($input->number('repeat'), self::madeDuration($input->text('duration')))
            : $alarm;
        $alarm = $input->has('summary') ? $alarm->withSummary($input->text('summary')) : $alarm;
        $alarm = $input->has('description') ? $alarm->withDescription($input->text('description')) : $alarm;
        foreach ($input->objects('extra') as $property) {
            $alarm = $alarm->withProperty(self::madeProperty($property));
        }
        foreach ($input->objects('components') as $component) {
            $alarm = $alarm->withComponent(self::madeComponent($component));
        }

        return $alarm;
    }

    private static function madeFreeBusy(Input $input): FreeBusy
    {
        $answer = new FreeBusy($input->text('uid'), new DateTimeImmutable($input->text('stamp')));
        $answer = $input->has('start') ? $answer->withStart(new DateTimeImmutable($input->text('start'))) : $answer;
        $answer = $input->has('end') ? $answer->withEnd(new DateTimeImmutable($input->text('end'))) : $answer;
        foreach ($input->objects('periods') as $period) {
            $answer = $answer->withPeriod(new BusyPeriod(
                BusyType::from(strtoupper($period->text('type'))),
                new DateTimeImmutable($period->text('from')),
                new DateTimeImmutable($period->text('until')),
            ));
        }
        foreach ($input->objects('extra') as $property) {
            $answer = $answer->withProperty(self::madeProperty($property));
        }
        foreach ($input->objects('components') as $component) {
            $answer = $answer->withComponent(self::madeComponent($component));
        }

        return $answer;
    }
}
