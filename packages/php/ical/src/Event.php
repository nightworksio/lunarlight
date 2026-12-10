<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use DateTimeImmutable;
use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Ical\Internal\Times;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An event: its identity, its times, what it says, and everything else it holds.
 *
 * The properties an event is typed by are read into its parts, and every other one is kept in
 * {@see Event::extra()} as it is written, in order, and every component it holds, such as an alarm,
 * in {@see Event::components()}. A typed property that cannot be read, a `STATUS` of a word RFC
 * 5545 does not name or a second `SUMMARY`, is kept there too, as written, rather than lost; only
 * the times an event is placed by are refused where they cannot be read.
 *
 * A dump shows which of its parts it has and how many others, never what they say: its texts are
 * held in a `SensitiveParameterValue`.
 */
final readonly class Event
{
    /** The name of an event's component. */
    public const string NAME = 'VEVENT';

    /** The properties whose text it holds: its identity, what it says, and its page. */
    private const array TEXTS = ['UID', 'SUMMARY', 'DESCRIPTION', 'LOCATION', 'URL'];

    /** Its texts, by the name of their property, out of every dump's reach. */
    private SensitiveParameterValue $texts;

    /**
     * @param array<string, string> $texts its `UID`, `SUMMARY`, `DESCRIPTION`, `LOCATION` and `URL`, by name
     * @param list<Property> $extra
     * @param list<Component> $components
     */
    private function __construct(
        #[SensitiveParameter]
        array $texts = [],
        private ?DateTimeImmutable $stamp = null,
        private ?int $sequence = null,
        private ?When $start = null,
        private ?When $end = null,
        private ?Duration $duration = null,
        private ?Status $status = null,
        private ?Transparency $transparency = null,
        #[SensitiveParameter]
        private array $extra = [],
        #[SensitiveParameter]
        private array $components = [],
        private ?int $line = null,
    ) {
        $this->texts = new SensitiveParameterValue($texts);
    }

    /**
     * An event to be written: `uid`, the identity it keeps through every change, which is unique in
     * the world, such as `<id>@<host>`, so that a calendar that reads it again updates it rather than
     * adding one; and `stamp`, the moment it is written, its `DTSTAMP`.
     */
    public static function new(#[SensitiveParameter] string $uid, DateTimeImmutable $stamp): self
    {
        return new self(['UID' => $uid], $stamp);
    }

    /**
     * The same event with each part given, and its stamp and its line as they are.
     *
     * @param array<string, string> $texts
     * @param list<Property> $extra
     * @param list<Component> $components
     */
    private function rebuilt(
        #[SensitiveParameter]
        array $texts,
        ?int $sequence,
        ?When $start,
        ?When $end,
        ?Duration $duration,
        ?Status $status,
        ?Transparency $transparency,
        #[SensitiveParameter]
        array $extra,
        #[SensitiveParameter]
        array $components,
    ): self {
        return new self(
            $texts,
            $this->stamp,
            $sequence,
            $start,
            $end,
            $duration,
            $status,
            $transparency,
            $extra,
            $components,
            $this->line,
        );
    }

    /** The same event with the text of the property `name`. */
    private function withText(string $name, #[SensitiveParameter] string $text): self
    {
        return $this->rebuilt(
            [...$this->texts(), $name => $text],
            $this->sequence,
            $this->start,
            $this->end,
            $this->duration,
            $this->status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /** @return array<string, string> */
    private function texts(): array
    {
        /** @var array<string, string> */
        return $this->texts->getValue();
    }

    /**
     * The same event, raised to version `sequence`: a change sent as a file raises it, so that a
     * calendar replaces the event it holds.
     */
    public function withSequence(int $sequence): self
    {
        return $this->rebuilt(
            $this->texts(),
            $sequence,
            $this->start,
            $this->end,
            $this->duration,
            $this->status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /** The same event, starting at `start`. */
    public function withStart(When $start): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $start,
            $this->end,
            $this->duration,
            $this->status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /**
     * The same event, ending at `end`, before which it lasts; for an event of whole days, the day
     * after its last. An event ends by an end or by a duration, so it has no duration.
     */
    public function withEnd(When $end): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            $end,
            null,
            $this->status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /**
     * The same event, lasting `duration` from its start. An event ends by an end or by a duration, so
     * it has no end.
     */
    public function withDuration(Duration $duration): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            null,
            $duration,
            $this->status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /** The same event with the title `summary`. */
    public function withSummary(#[SensitiveParameter] string $summary): self
    {
        return $this->withText('SUMMARY', $summary);
    }

    /** The same event with the text `description`. */
    public function withDescription(#[SensitiveParameter] string $description): self
    {
        return $this->withText('DESCRIPTION', $description);
    }

    /** The same event at the place `location`. */
    public function withLocation(#[SensitiveParameter] string $location): self
    {
        return $this->withText('LOCATION', $location);
    }

    /** The same event with the page `url` of what it stands for. */
    public function withUrl(#[SensitiveParameter] string $url): self
    {
        return $this->withText('URL', $url);
    }

    /** The same event with the status `status`. */
    public function withStatus(Status $status): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            $this->end,
            $this->duration,
            $status,
            $this->transparency,
            $this->extra,
            $this->components,
        );
    }

    /** The same event, taking its time or leaving it free. */
    public function withTransparency(Transparency $transparency): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            $this->end,
            $this->duration,
            $this->status,
            $transparency,
            $this->extra,
            $this->components,
        );
    }

    /** The same event with `property` after its other properties, written after the ones it is typed by. */
    public function withProperty(Property $property): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            $this->end,
            $this->duration,
            $this->status,
            $this->transparency,
            [...$this->extra, $property],
            $this->components,
        );
    }

    /** The same event holding `component`, such as an alarm. */
    public function withComponent(Component $component): self
    {
        return $this->rebuilt(
            $this->texts(),
            $this->sequence,
            $this->start,
            $this->end,
            $this->duration,
            $this->status,
            $this->transparency,
            $this->extra,
            [...$this->components, $component],
        );
    }

    /**
     * The event `component` holds, which is a `VEVENT`.
     *
     * @throws IcalError {@see Reason::Value} where a `DTSTART`, a `DTEND` or a `DURATION` cannot be
     *                   read or is given twice, and {@see Reason::EndAndDuration} where it has both of the last
     *                   two, each on the line of the property
     * @throws PcreFailed
     */
    public static function read(Component $component): self
    {
        $texts = [];
        $extra = [];
        $stamp = $sequence = $start = $end = $duration = $status = $transparency = null;
        foreach ($component->properties() as $property) {
            $name = $property->name();
            $refused = new IcalError(Reason::Value, $property->line());
            $typed = true;
            if ($name === 'DTSTART') {
                $start = $start === null ? Times::read($property) ?? throw $refused : throw $refused;
            } elseif ($name === 'DTEND') {
                $end = $end === null ? Times::read($property) ?? throw $refused : throw $refused;
            } elseif ($name === 'DURATION') {
                $duration = $duration === null ? Duration::parse($property->value()) ?? throw $refused : throw $refused;
            } elseif (\in_array($name, self::TEXTS, true) && !isset($texts[$name])) {
                $texts[$name] = $name === 'URL' ? $property->value() : $property->asText();
            } elseif ($name === 'DTSTAMP' && $stamp === null) {
                $stamp = Times::read($property)?->moment();
                $typed = $stamp !== null;
            } elseif ($name === 'SEQUENCE' && $sequence === null) {
                $sequence = self::sequenceOf($property->value());
                $typed = $sequence !== null;
            } elseif ($name === 'STATUS' && $status === null) {
                $status = Status::tryFrom(strtoupper($property->value()));
                $typed = $status !== null;
            } elseif ($name === 'TRANSP' && $transparency === null) {
                $transparency = Transparency::tryFrom(strtoupper($property->value()));
                $typed = $transparency !== null;
            } else {
                $typed = false;
            }
            if (!$typed) {
                $extra[] = $property;
            }
        }
        if ($end !== null && $duration !== null) {
            $lines = array_filter(
                array_map(
                    static fn(Property $property): ?int => $property->line(),
                    [...$component->findAll('DTEND'), ...$component->findAll('DURATION')],
                ),
                static fn(?int $line): bool => $line !== null,
            );

            throw new IcalError(Reason::EndAndDuration, $lines === [] ? null : max($lines));
        }

        return new self(
            $texts,
            $stamp,
            $sequence,
            $start,
            $end,
            $duration,
            $status,
            $transparency,
            $extra,
            $component->components(),
            $component->line(),
        );
    }

    /** The version a `SEQUENCE` writes: an optional `+` and digits, at most what a Rust `u32` holds. */
    private static function sequenceOf(#[SensitiveParameter] string $value): ?int
    {
        if (preg_match('/^\+?(\d+)$/D', $value, $digits) !== 1) {
            return null;
        }
        $number = ltrim($digits[1], '0');

        return \strlen($number) > 10 || (int) $number > 4_294_967_295 ? null : (int) $number;
    }

    /**
     * The component that writes it: its identity, its times and what it says first, in that order,
     * then every other property and every component it holds.
     *
     * @throws IcalError {@see Reason::Year} where a time is outside the years 0 to 9999
     * @throws PcreFailed
     */
    public function toComponent(): Component
    {
        $year = static fn(): IcalError => new IcalError(Reason::Year);
        $texts = $this->texts();
        $properties = [];
        if (isset($texts['UID'])) {
            $properties[] = Property::text('UID', $texts['UID']);
        }
        if ($this->sequence !== null) {
            $properties[] = Property::raw('SEQUENCE', (string) $this->sequence);
        }
        if ($this->stamp !== null) {
            $properties[] = Property::raw('DTSTAMP', Times::utc($this->stamp) ?? throw $year());
        }
        foreach (['DTSTART' => $this->start, 'DTEND' => $this->end] as $name => $when) {
            if ($when !== null) {
                $properties[] = Times::property($when, $name) ?? throw $year();
            }
        }
        if ($this->duration !== null) {
            $properties[] = Property::raw('DURATION', (string) $this->duration);
        }
        foreach (['SUMMARY', 'DESCRIPTION', 'LOCATION'] as $name) {
            if (isset($texts[$name])) {
                $properties[] = Property::text($name, $texts[$name]);
            }
        }
        if (isset($texts['URL'])) {
            $properties[] = Property::raw('URL', $texts['URL']);
        }
        if ($this->status !== null) {
            $properties[] = Property::raw('STATUS', $this->status->value);
        }
        if ($this->transparency !== null) {
            $properties[] = Property::raw('TRANSP', $this->transparency->value);
        }

        return new Component(self::NAME, [...$properties, ...$this->extra], $this->components);
    }

    /** Its identity, `UID`, unique in the world. */
    public function uid(): ?string
    {
        return $this->texts()['UID'] ?? null;
    }

    /** The moment it was written, `DTSTAMP`, where it is one in UTC. */
    public function stamp(): ?DateTimeImmutable
    {
        return $this->stamp;
    }

    /** Its version, `SEQUENCE`. */
    public function sequence(): ?int
    {
        return $this->sequence;
    }

    /** When it starts, `DTSTART`. */
    public function start(): ?When
    {
        return $this->start;
    }

    /** When it ends, `DTEND`, before which it lasts. */
    public function end(): ?When
    {
        return $this->end;
    }

    /** How long it lasts from its start, `DURATION`. */
    public function duration(): ?Duration
    {
        return $this->duration;
    }

    /** Its title, `SUMMARY`. */
    public function summary(): ?string
    {
        return $this->texts()['SUMMARY'] ?? null;
    }

    /** Its text, `DESCRIPTION`. */
    public function description(): ?string
    {
        return $this->texts()['DESCRIPTION'] ?? null;
    }

    /** Its place, `LOCATION`. */
    public function location(): ?string
    {
        return $this->texts()['LOCATION'] ?? null;
    }

    /** The page of what it stands for, `URL`. */
    public function url(): ?string
    {
        return $this->texts()['URL'] ?? null;
    }

    /** Whether it is sure to happen, `STATUS`. */
    public function status(): ?Status
    {
        return $this->status;
    }

    /** Whether it takes its time, `TRANSP`. */
    public function transparency(): ?Transparency
    {
        return $this->transparency;
    }

    /**
     * Every property it is not typed by, and every typed one that could not be read, as written, in
     * order.
     *
     * @return list<Property>
     */
    public function extra(): array
    {
        return $this->extra;
    }

    /** @return list<Component> the components it holds, such as its alarms, in order */
    public function components(): array
    {
        return $this->components;
    }

    /** The line its `BEGIN` was read from; `null` for one that was made. */
    public function line(): ?int
    {
        return $this->line;
    }

    /**
     * Which of its parts it has and how many others, never what they say.
     *
     * @return array<string, bool|int|null>
     */
    public function __debugInfo(): array
    {
        return [
            'start' => $this->start !== null,
            'end' => $this->end !== null,
            'duration' => $this->duration !== null,
            'extra' => \count($this->extra),
            'components' => \count($this->components),
            'line' => $this->line,
        ];
    }
}
