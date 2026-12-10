<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Tests;

use DateTimeImmutable;
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\Duration;
use Lunarlight\Ical\Event;
use Lunarlight\Ical\Form;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Param;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Status;
use Lunarlight\Ical\Text;
use Lunarlight\Ical\Transparency;
use Lunarlight\Ical\When;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Every vector of `vectors/ical/`, whose shapes are written at the head of
 * `crates/lunarlight-ical/tests/vectors.rs`. A case's kind is told by its directory, and a case of
 * any other is refused rather than answered as one it resembles.
 *
 * The cases of recurrence and zones are passed over: PHP reaches them through the extension
 * alone, and this package, which the extension replaces, does not answer them. Each is named, so
 * the list empties as the package goes.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ical';

    /** The cases passed over, by the start of their paths. */
    private const array PASSED_OVER = [
        'rule/',
        'expand/',
        'vtimezone/',
        'write/recurrence/',
        'write/zones/',
        'events/rfc5545/anniversary',
        'alarm/',
        'freebusy/',
        'busy/',
        'events/alarms/',
        'events/exported-with-a-time-zone',
        'write/alarms/',
        'write/free-busy/',
        'write/a-reminder-with-an-alarm',
        'write/a-deadline-of-a-whole-day',
    ];

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            static fn(string $case): bool => !self::passedOver($case),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /** Each case passed over is a case there is, so the list holds nothing it need not. */
    public function testEachCasePassedOverIsOneThereIs(): void
    {
        $cases = array_keys(parent::vectors());
        foreach (self::PASSED_OVER as $start) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, $start)),
                $start,
            );
        }
    }

    private static function passedOver(string $case): bool
    {
        foreach (self::PASSED_OVER as $start) {
            if (str_starts_with($case, $start)) {
                return true;
            }
        }

        return false;
    }

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'fold' => Text::fold($input->text('line')),
                'escape' => Text::escaped($input->text('text')),
                'unescape' => Text::unescaped($input->text('value')),
                'read' => array_map(
                    static fn(Calendar $calendar): array => self::component($calendar->component()),
                    self::read($input),
                ),
                'events' => self::events($input),
                'write' => self::write($input),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
            }];
        } catch (IcalError $refused) {
            return $refused->line() === null
                ? ['error' => $refused->kind()]
                : ['error' => $refused->kind(), 'line' => $refused->line()];
        }
    }

    /** A case of a kind this runner does not know is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->expectException(RuntimeException::class);
        $this->answer(Input::of('input', (object) []));
    }

    /** @return list<Calendar> */
    private static function read(Input $input): array
    {
        $text = $input->maybe('text');
        $base64 = $input->maybe('base64');
        $bytes = match (true) {
            $text !== null && $base64 === null => $text,
            $text === null && $base64 !== null => (string) base64_decode($base64, true),
            default => throw new RuntimeException('a file is a text or base64, one of them'),
        };
        $set = $input->object('limits');
        $bound = static fn(string $key, int $default): int => $set->has($key) ? $set->number($key) : $default;
        $limits = new Limits(
            $bound('bytes', Limits::MOST_BYTES),
            $bound('line_bytes', Limits::MOST_LINE_BYTES),
            $bound('components', Limits::MOST_COMPONENTS),
            $bound('properties', Limits::MOST_PROPERTIES),
            $bound('params', Limits::MOST_PARAMS),
            $bound('depth', Limits::MOST_DEPTH),
        );

        return Calendar::readAll($bytes, $limits);
    }

    /** @return list<array<string, mixed>> */
    private static function events(Input $input): array
    {
        $all = [];
        foreach (self::read($input) as $calendar) {
            foreach ($calendar->events() as $event) {
                $all[] = self::event($event);
            }
        }

        return $all;
    }

    /** @return array<string, mixed> */
    private static function property(Property $property): array
    {
        $params = array_map(
            static fn(Param $param): array => ['name' => $param->name(), 'values' => $param->values()],
            $property->params(),
        );

        return [
            'name' => $property->name(),
            ...($params === [] ? [] : ['params' => $params]),
            'value' => $property->value(),
        ];
    }

    /** @return array<string, mixed> */
    private static function component(Component $component): array
    {
        return [
            'name' => $component->name(),
            'properties' => array_map(self::property(...), $component->properties()),
            'components' => array_map(self::component(...), $component->components()),
        ];
    }

    /**
     * `when` as the vectors write a time.
     *
     * @return array<string, string>
     */
    private static function time(When $when): array
    {
        $date = \sprintf('%04d-%02d-%02d', $when->year, $when->month, $when->day);
        $wall = \sprintf('%sT%02d:%02d:%02d', $date, $when->hour, $when->minute, $when->second);

        return match ($when->form) {
            Form::Date => ['date' => $date],
            Form::Floating => ['floating' => $wall],
            Form::Utc => ['utc' => "{$wall}Z"],
            Form::Zoned => ['zoned' => $wall, 'zone' => (string) $when->zone],
        };
    }

    /** @return array<string, mixed> */
    private static function event(Event $event): array
    {
        $stamp = $event->stamp();

        return array_filter([
            'uid' => $event->uid(),
            'stamp' => $stamp === null ? null : self::time(When::utc($stamp))['utc'],
            'sequence' => $event->sequence(),
            'start' => $event->start() === null ? null : self::time($event->start()),
            'end' => $event->end() === null ? null : self::time($event->end()),
            'duration' => $event->duration() === null ? null : (string) $event->duration(),
            'summary' => $event->summary(),
            'description' => $event->description(),
            'location' => $event->location(),
            'url' => $event->url(),
            'status' => $event->status() === null ? null : strtolower($event->status()->value),
            'transparency' => $event->transparency() === null ? null : strtolower($event->transparency()->value),
            'extra' => $event->extra() === [] ? null : array_map(self::property(...), $event->extra()),
            'components' => $event->components() === [] ? null : array_map(self::component(...), $event->components()),
        ], static fn(mixed $part): bool => $part !== null);
    }

    /** A time as the vectors write one, in one of its four forms. */
    private static function made(Input $time): When
    {
        foreach (['date', 'floating', 'zoned', 'utc'] as $form) {
            $text = $time->maybe($form);
            if ($text === null) {
                continue;
            }
            if ($form === 'utc') {
                return When::utc(new DateTimeImmutable($text));
            }
            if (preg_match('/^(-?\d+)-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}):(\d{2}))?$/D', $text, $part) !== 1) {
                throw new RuntimeException("{$text} is no time");
            }
            $parts = array_map(intval(...), \array_slice($part + array_fill(0, 7, '0'), 1, 6));
            [$year, $month, $day, $hour, $minute, $second] = $parts;

            return match ($form) {
                'date' => When::date($year, $month, $day),
                'floating' => When::floating($year, $month, $day, $hour, $minute, $second),
                default => When::zoned($year, $month, $day, $hour, $minute, $second, $time->text('zone')),
            };
        }

        throw new RuntimeException('a time is in one of its four forms');
    }

    private static function written(Input $written): Property
    {
        $name = $written->text('name');
        $text = $written->maybe('text');
        $raw = $written->maybe('raw');
        $texts = $written->has('texts') ? $written->texts('texts') : null;
        $property = match (true) {
            $text !== null && $raw === null && $texts === null => Property::text($name, $text),
            $text === null && $raw !== null && $texts === null => Property::raw($name, $raw),
            $text === null && $raw === null && $texts !== null => Property::texts($name, $texts),
            default => throw new RuntimeException('a property to write has one of text, texts and raw'),
        };
        foreach ($written->objects('params') as $param) {
            $property = $property->withParam($param->text('name'), $param->texts('values'));
        }

        return $property;
    }

    private static function part(Input $part): Component
    {
        $component = new Component($part->text('name'));
        foreach ($part->objects('properties') as $written) {
            $component = $component->withProperty(self::written($written));
        }
        foreach ($part->objects('components') as $inner) {
            $component = $component->withComponent(self::part($inner));
        }

        return $component;
    }

    private static function happening(Input $input): Event
    {
        $event = Event::new($input->text('uid'), new DateTimeImmutable($input->text('stamp')));
        if ($input->has('sequence')) {
            $event = $event->withSequence($input->number('sequence'));
        }
        if ($input->has('start')) {
            $event = $event->withStart(self::made($input->object('start')));
        }
        if ($input->has('end')) {
            $event = $event->withEnd(self::made($input->object('end')));
        }
        $duration = $input->maybe('duration');
        if ($duration !== null) {
            $event = $event->withDuration(Duration::parse($duration) ?? throw new RuntimeException('no length'));
        }
        $texts = [
            'summary' => static fn(Event $event, string $text): Event => $event->withSummary($text),
            'description' => static fn(Event $event, string $text): Event => $event->withDescription($text),
            'location' => static fn(Event $event, string $text): Event => $event->withLocation($text),
            'url' => static fn(Event $event, string $text): Event => $event->withUrl($text),
        ];
        foreach ($texts as $key => $with) {
            $text = $input->maybe($key);
            if ($text !== null) {
                $event = $with($event, $text);
            }
        }
        $status = $input->maybe('status');
        if ($status !== null) {
            $event = $event->withStatus(Status::from(strtoupper($status)));
        }
        $transparency = $input->maybe('transparency');
        if ($transparency !== null) {
            $event = $event->withTransparency(Transparency::from(strtoupper($transparency)));
        }
        foreach ($input->objects('extra') as $written) {
            $event = $event->withProperty(self::written($written));
        }
        foreach ($input->objects('components') as $part) {
            $event = $event->withComponent(self::part($part));
        }

        return $event;
    }

    private static function write(Input $input): string
    {
        $calendar = Calendar::new($input->text('product'));
        foreach ($input->objects('properties') as $written) {
            $calendar = $calendar->withProperty(self::written($written));
        }
        foreach ($input->objects('events') as $happening) {
            $calendar = $calendar->withEvent(self::happening($happening));
        }
        foreach ($input->objects('components') as $part) {
            $calendar = $calendar->withComponent(self::part($part));
        }

        return $calendar->write();
    }
}
