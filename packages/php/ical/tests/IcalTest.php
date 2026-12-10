<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Tests;

use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\Duration;
use Lunarlight\Ical\Event;
use Lunarlight\Ical\Form;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Reason;
use Lunarlight\Ical\Status;
use Lunarlight\Ical\Text;
use Lunarlight\Ical\Transparency;
use Lunarlight\Ical\When;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class IcalTest extends TestCase
{
    private static function now(): DateTimeImmutable
    {
        return new DateTimeImmutable('2026-12-03T10:00:00Z');
    }

    public function testAFileIsWrittenInOneFixedOrderWithCrlfLineEndsTheFrameFirst(): void
    {
        $event = Event::new('a@example.nl', self::now())
            ->withStart(When::utc(new DateTimeImmutable('2026-12-24T09:00:00Z')))
            ->withEnd(When::utc(new DateTimeImmutable('2026-12-24T10:00:00Z')))
            ->withSummary('Kerst; borrel')
            ->withDescription("Regel 1\n\nRegel 2")
            ->withLocation('Zaal, boven')
            ->withUrl('https://example.nl/x')
            ->withStatus(Status::Confirmed);
        $file = Calendar::new('-//Voorbeeld//Website//NL')
            ->withProperty(Property::raw('METHOD', 'PUBLISH'))
            ->withProperty(Property::text('X-WR-CALNAME', 'Agenda'))
            ->withEvent($event)
            ->write();
        self::assertSame(
            implode("\r\n", [
                'BEGIN:VCALENDAR',
                'VERSION:2.0',
                'PRODID:-//Voorbeeld//Website//NL',
                'METHOD:PUBLISH',
                'X-WR-CALNAME:Agenda',
                'BEGIN:VEVENT',
                'UID:a@example.nl',
                'DTSTAMP:20261203T100000Z',
                'DTSTART:20261224T090000Z',
                'DTEND:20261224T100000Z',
                'SUMMARY:Kerst\; borrel',
                'DESCRIPTION:Regel 1\n\nRegel 2',
                'LOCATION:Zaal\, boven',
                'URL:https://example.nl/x',
                'STATUS:CONFIRMED',
                'END:VEVENT',
                'END:VCALENDAR',
                '',
            ]),
            $file,
        );
    }

    public function testATextTypedByAPersonNeverStartsAPropertyOfItsOwn(): void
    {
        $event = Event::new("u\r\nATTENDEE:x", self::now())
            ->withSummary("t\r\nATTENDEE:mailto:x@y.nl")
            ->withLocation("Naam\r\nMETHOD:REQUEST")
            ->withProperty(Property::raw('ORGANIZER', 'mailto:o@y.nl')->withParam('CN', ["o\nX-EVIL:3"]));
        $file = Calendar::new("p\r\nX-EVIL:1")
            ->withProperty(Property::raw('METHOD', 'PUBLISH'))
            ->withEvent($event)
            ->write();
        $names = [];
        foreach (explode("\r\n", $file) as $line) {
            if ($line !== '' && $line[0] !== ' ') {
                $names[] = preg_split('/[:;]/', $line)[0] ?? '';
            }
        }
        self::assertNotContains('ATTENDEE', $names);
        self::assertNotContains('X-EVIL', $names);
        self::assertCount(1, array_keys($names, 'METHOD', true));
        $read = Calendar::read($file)->events()[0];
        self::assertSame("u\nATTENDEE:x", $read->uid());
        self::assertSame("o\nX-EVIL:3", $read->extra()[0]->findParam('cn')?->value());
    }

    public function testAUrlWithALineBreakIsRefusedRatherThanWritten(): void
    {
        $event = Event::new('u', self::now())->withUrl("https://x\r\nX-EVIL:3");
        $refused = self::refused(static fn() => Calendar::new('p')->withEvent($event)->write());
        self::assertSame(['control', null], [$refused->kind(), $refused->line()]);
        self::assertSame(Reason::Control, $refused->reason());
        self::assertSame('a value holds a control character', $refused->getMessage());
    }

    public function testWhatIsWrittenReadsBackAsItWas(): void
    {
        $event = Event::new('a@example.com', self::now())
            ->withSequence(7)
            ->withStart(When::zoned(2027, 3, 6, 10, 0, 0, 'Europe/Amsterdam'))
            ->withDuration(new Duration(false, 0, 1800))
            ->withSummary('Bezichtiging ' . str_repeat('é', 80))
            ->withStatus(Status::Tentative)
            ->withTransparency(Transparency::Transparent)
            ->withComponent(new Component('valarm'));
        $file = Calendar::new('p')->withEvent($event)->write();
        foreach (explode("\r\n", $file) as $line) {
            self::assertLessThanOrEqual(Text::MOST_LINE_OCTETS, \strlen($line));
        }
        $back = Calendar::read($file)->events()[0];
        self::assertSame($event->uid(), $back->uid());
        self::assertEquals($event->start(), $back->start());
        self::assertSame('PT30M', (string) $back->duration());
        self::assertSame($event->summary(), $back->summary());
        self::assertSame(
            [Status::Tentative, Transparency::Transparent, 7],
            [$back->status(), $back->transparency(), $back->sequence()],
        );
        self::assertEquals(self::now(), $back->stamp());
        self::assertSame('VALARM', $back->components()[0]->name());
        self::assertSame(4, $back->line());
        self::assertNull($back->end());
        self::assertNull($back->description());
        self::assertNull($back->location());
        self::assertNull($back->url());
    }

    public function testAnEventEndsByAnEndOrByADuration(): void
    {
        $ended = Event::new('u', self::now())->withDuration(new Duration(false, 1, 0))->withEnd(When::date(2026, 1, 2));
        self::assertNull($ended->duration());
        self::assertSame(['UID', 'DTSTAMP', 'DTEND'], self::names($ended->toComponent()));
        $lasting = $ended->withDuration(Duration::parse('P1D') ?? throw new InvalidArgumentException());
        self::assertNull($lasting->end());
        self::assertSame(['UID', 'DTSTAMP', 'DURATION'], self::names($lasting->toComponent()));
        $both = new Component('VEVENT', [Property::raw('DTEND', '20261224'), Property::raw('DURATION', 'PT1H')]);
        $refused = self::refused(static fn() => Event::read($both));
        self::assertSame(['end_and_duration', null], [$refused->kind(), $refused->line()]);
    }

    public function testATimePastFourDigitsOfYearsIsRefusedWhenWritten(): void
    {
        foreach ([
            Event::new('u', new DateTimeImmutable('-0001-06-01T00:00:00Z')),
            Event::new('u', self::now())->withStart(When::date(-1, 1, 1)),
            Event::new('u', new DateTimeImmutable('@0')->setDate(10_000, 1, 1)),
        ] as $event) {
            self::assertSame('year', self::refused(static fn() => $event->toComponent())->kind());
        }
    }

    /** @return iterable<string, array{callable(): mixed}> */
    public static function noTimes(): iterable
    {
        yield 'no such day' => [static fn() => When::date(2026, 2, 30)];
        yield 'a year past 9999' => [static fn() => When::date(10_000, 1, 1)];
        yield 'an hour past 23' => [static fn() => When::floating(2026, 1, 1, 24, 0, 0)];
        yield 'a minute past 59' => [static fn() => When::floating(2026, 1, 1, 0, 60, 0)];
        yield 'a second past 59' => [static fn() => When::floating(2026, 1, 1, 0, 0, 60)];
        yield 'a negative hour' => [static fn() => When::floating(2026, 1, 1, -1, 0, 0)];
        yield 'a negative minute' => [static fn() => When::floating(2026, 1, 1, 0, -1, 0)];
        yield 'a negative second' => [static fn() => When::floating(2026, 1, 1, 0, 0, -1)];
        yield 'a zone without a name' => [static fn() => When::zoned(2026, 1, 1, 0, 0, 0, '')];
        yield 'a negative day' => [static fn() => new Duration(false, -1, 0)];
        yield 'negative seconds' => [static fn() => new Duration(false, 0, -1)];
        yield 'days past a u32' => [static fn() => new Duration(false, 4_294_967_296, 0)];
        yield 'seconds past a u32' => [static fn() => new Duration(false, 0, 4_294_967_296)];
    }

    /** @param callable(): mixed $made */
    #[DataProvider('noTimes')]
    public function testPartsThatNameNoTimeAreRefused(callable $made): void
    {
        $this->expectException(InvalidArgumentException::class);
        $made();
    }

    public function testATimeHasItsFormAndOnlyAMomentInUtcIsAMoment(): void
    {
        $utc = When::utc(new DateTimeImmutable('2026-12-24T09:00:00.9+01:00'));
        self::assertSame(
            [Form::Utc, 2026, 12, 24, 8, 0, 0],
            [$utc->form, $utc->year, $utc->month, $utc->day, $utc->hour, $utc->minute, $utc->second],
        );
        self::assertEquals(new DateTimeImmutable('2026-12-24T08:00:00Z'), $utc->moment());
        self::assertNull(When::date(2026, 12, 24)->moment());
        self::assertSame('Europe/Amsterdam', When::zoned(2026, 1, 1, 0, 0, 0, 'Europe/Amsterdam')->zone);
        self::assertSame(Form::Date, When::date(0, 2, 29)->form);
    }

    public function testALengthHasItsPartsAndOneSpelling(): void
    {
        $duration = Duration::parse('-P2DT3S');
        self::assertNotNull($duration);
        self::assertSame([true, 2, 3], [$duration->negative, $duration->days, $duration->seconds]);
        self::assertFalse(new Duration(true, 0, 0)->negative);
        self::assertSame('PT24H', (string) new Duration(false, 0, 86_400));
        self::assertNull(Duration::parse("P1D\n"));
    }

    public function testEachLimitIsSetByItsNameAndAnsweredByMost(): void
    {
        $limits = new Limits()->bytes(1)->lineBytes(2)->components(3)->properties(4)->params(5)->depth(6);
        self::assertSame(
            [1, 2, 3, 4, 5, 6],
            [
                $limits->mostBytes(),
                $limits->mostLineBytes(),
                $limits->mostComponents(),
                $limits->mostProperties(),
                $limits->mostParams(),
                $limits->mostDepth(),
            ],
        );
        $this->expectException(InvalidArgumentException::class);
        new Limits()->depth(-1);
    }

    public function testARefusalSaysItsLineItsReasonAndItsLimit(): void
    {
        $long = "BEGIN:VCALENDAR\r\nX:" . str_repeat('a', 20);
        $refused = self::refused(static fn() => Calendar::read($long, new Limits()->lineBytes(15)));
        self::assertSame('line 2: a line is longer than is read, which is 15 bytes', $refused->getMessage());
        self::assertSame(15, $refused->most());
        foreach ([
            [Reason::TooManyComponents, 'components'],
            [Reason::TooManyProperties, 'properties'],
            [Reason::TooManyParams, 'values'],
            [Reason::TooDeep, 'levels'],
            [Reason::TooLarge, 'bytes'],
        ] as [$reason, $unit]) {
            self::assertStringEndsWith("which is 7 {$unit}", new IcalError($reason, null, 7)->getMessage());
        }
        self::assertNull(new IcalError(Reason::Name)->most());
    }

    public function testOneCalendarIsReadAndMoreAreRefusedWhereTheSecondBegins(): void
    {
        $one = "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n";
        self::assertSame('VCALENDAR', Calendar::read($one)->component()->name());
        $refused = self::refused(static fn() => Calendar::read($one . $one));
        self::assertSame(['several', 3], [$refused->kind(), $refused->line()]);
        self::assertCount(2, Calendar::readAll($one . $one));
    }

    public function testANameIsHeldInUpperCaseAndFoundInAny(): void
    {
        $property = Property::raw('x-wr-calname', 'a')->withParam('language', ['nl']);
        $component = new Component('vevent')->withProperty($property)->withProperty(Property::raw('X-WR-CALNAME', 'b'));
        self::assertSame('VEVENT', $component->name());
        self::assertSame($property, $component->find('X-Wr-Calname'));
        self::assertCount(2, $component->findAll('x-WR-calname'));
        self::assertNull($component->find('SUMMARY'));
        self::assertNull($property->findParam('TZID'));
        self::assertSame(['nl'], $property->params()[0]->values());
        self::assertSame('', Property::raw('X', '')->withParam('X-NONE', [])->params()[0]->value());
        self::assertNull($property->line());
        self::assertNull($component->line());
    }

    public function testATextIsEscapedWhenItsPropertyIsMadeAndReadBackWhole(): void
    {
        $property = Property::text('SUMMARY', "a;b,c\nd");
        self::assertSame('a\;b\,c\nd', $property->value());
        self::assertSame("a;b,c\nd", $property->asText());
        $list = Property::texts('CATEGORIES', ['a,b', 'c', 'é\\']);
        self::assertSame('a\,b,c,é\\\\', $list->value());
        self::assertSame(['a,b', 'c', 'é\\'], $list->asTexts());
        self::assertSame(['', ''], Property::raw('X', ',')->asTexts());
    }

    public function testNothingAValueSaysIsShown(): void
    {
        $property = Property::text('DESCRIPTION', 'password hunter2')->withParam('CN', ['secret name']);
        $event = Event::new('secret-uid', self::now())->withSummary('password hunter2')->withProperty($property);
        $calendar = Calendar::new('secret product')->withEvent($event);
        foreach ([$property, $event, $calendar, $calendar->component(), $property->params()[0]] as $value) {
            $dumped = print_r($value, true) . var_export($value, true) . json_encode($value);
            self::assertStringNotContainsString('hunter2', $dumped);
            self::assertStringNotContainsString('secret', $dumped);
        }
        self::assertSame(['name' => 'DESCRIPTION', 'params' => ['CN'], 'line' => null], $property->__debugInfo());
        self::assertSame(['name' => 'CN', 'values' => 1], $property->params()[0]->__debugInfo());
        self::assertSame(
            ['start' => false, 'end' => false, 'duration' => false, 'extra' => 1, 'components' => 0, 'line' => null],
            $event->__debugInfo(),
        );
        self::assertSame(
            ['name' => 'VCALENDAR', 'properties' => 2, 'components' => 1, 'line' => null],
            $calendar->component()->__debugInfo(),
        );
        self::assertSame(['component' => $calendar->component()], $calendar->__debugInfo());
    }

    public function testAComponentNestedPastAnyStackIsWritten(): void
    {
        $component = new Component('X-0');
        for ($level = 0; $level < 2000; ++$level) {
            $component = new Component('X-1')->withComponent($component);
        }
        $written = Calendar::new('p')->withComponent($component)->write();
        self::assertSame(2002, substr_count($written, 'BEGIN:'));
    }

    public function testLinesAreFoldedAt75OctetsAndNeverInsideACharacter(): void
    {
        $line = 'DESCRIPTION:' . str_repeat('é', 100);
        $pieces = explode("\r\n", Text::fold($line));
        self::assertGreaterThan(2, \count($pieces));
        $joined = $pieces[0];
        foreach (\array_slice($pieces, 1) as $piece) {
            self::assertSame(' ', $piece[0]);
            $joined .= substr($piece, 1);
        }
        self::assertSame($line, $joined);
        self::assertSame(str_repeat('a', 75) . "\r\n " . str_repeat('a', 25), Text::fold(str_repeat('a', 100)));
    }

    /** @return list<string> */
    private static function names(Component $component): array
    {
        return array_map(static fn(Property $property): string => $property->name(), $component->properties());
    }

    /** @param callable(): mixed $run */
    private static function refused(callable $run): IcalError
    {
        try {
            $run();
        } catch (IcalError $refused) {
            return $refused;
        }
        self::fail('it was not refused');
    }
}
