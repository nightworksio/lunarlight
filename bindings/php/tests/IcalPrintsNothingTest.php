<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Ical;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Ical\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made, printed every way PHP prints an object and refused by
 * `serialize`. A value of a calendar may be anything its author wrote, a password to a meeting
 * among them, so each is behind a method and no dump shows one.
 */
final class IcalPrintsNothingTest extends TestCase
{
    private const string SECRET = 'n0t-a-real-one-4u';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        Ical\When::class, Ical\Period::class, Ical\Param::class, Ical\Property::class, Ical\ByDay::class,
        Ical\Trigger::class, Ical\Rdate::class, Ical\Busy::class, Ical\Occurrence::class, Ical\Expansion::class,
        Ical\Firing::class, Ical\Alarms::class, Ical\Events::class,
    ];

    /**
     * Every class of ical the extension registers, as each other component's `made()` lists its
     * own.
     *
     * @return array<class-string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        $at = static fn(): DateTimeImmutable => new DateTimeImmutable('2026-07-01T09:00:00Z');
        $when = static fn(): Ical\When => Ical\When::zoned(2026, 7, 1, 9, 0, 0, self::SECRET);
        $utc = static fn(): Ical\When => Ical\When::utc($at());
        $length = static fn(): Ical\Duration => new Ical\Duration(true, 0, 60);
        $property = static fn(): Ical\Property => Ical\Property::text('X-NOTE', self::SECRET)
            ->withParam('X-PIN', [self::SECRET]);
        $component = static fn(): Ical\Component => new Ical\Component('VTODO')->withProperty($property());
        $alarm = static fn(): Ical\Alarm => new Ical\Alarm(self::SECRET, Ical\Trigger::relative($length()))
            ->withSummary(self::SECRET)->withDescription(self::SECRET);
        $event = static fn(): Ical\Event => new Ical\Event(self::SECRET, $at())
            ->withStart($utc())->withSummary(self::SECRET)->withDescription(self::SECRET)
            ->withLocation(self::SECRET)->withUrl(self::SECRET)->withAlarm($alarm())
            ->withRdate($utc())->withProperty($property())->withComponent($component());
        $calendar = static fn(): Ical\Calendar => new Ical\Calendar(self::SECRET)->withEvent($event());
        $window = static fn(): Ical\Window => new Ical\Window($at()->modify('-1 day'), $at()->modify('+1 day'));
        $period = static fn(): Ical\BusyPeriod => new Ical\BusyPeriod(Ical\BusyType::Busy, $at(), $at());

        return array_map(static fn(Closure $made): array => [$made, self::SECRET], [
            Ical\IcalError::class => static fn(): object => Printing::thrown(
                static fn(): mixed => Ical\Calendar::read(self::SECRET),
            ),
            Ical\Limits::class => static fn(): object => new Ical\Limits(),
            Ical\When::class => $when,
            Ical\Duration::class => $length,
            Ical\Period::class => static fn(): object => Ical\Period::lasting($when(), $length()),
            Ical\Param::class => static fn(): object => $property()->params()[0],
            Ical\Property::class => $property,
            Ical\Component::class => $component,
            Ical\Rule::class => static fn(): object => new Ical\Rule('FREQ=DAILY'),
            Ical\ByDay::class => static fn(): object => new Ical\Rule('FREQ=WEEKLY;BYDAY=MO')->days()[0],
            Ical\Trigger::class => static fn(): object => Ical\Trigger::relative($length()),
            Ical\Alarm::class => $alarm,
            Ical\Rdate::class => static fn(): object => $event()->rdates()[0],
            Ical\Event::class => $event,
            Ical\BusyPeriod::class => $period,
            Ical\Busy::class => static fn(): object => $calendar()->busy($window()),
            Ical\FreeBusy::class => static fn(): object => new Ical\FreeBusy(self::SECRET, $at())
                ->withProperty($property())->withPeriod($period()),
            Ical\Events::class => static fn(): object => $calendar()->events(),
            Ical\Window::class => $window,
            Ical\Occurrence::class => static fn(): object => $calendar()->occurrences($window())->occurrences()[0],
            Ical\Expansion::class => static fn(): object => $calendar()->occurrences($window()),
            Ical\Firing::class => static fn(): object => $calendar()->alarms($window())->fired()[0],
            Ical\Alarms::class => static fn(): object => $calendar()->alarms($window()),
            Ical\Calendar::class => $calendar,
        ]) + [Ical\Text::class => [null, self::SECRET]];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $object = (self::made()[$class][0] ?? self::fail($class))();
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
