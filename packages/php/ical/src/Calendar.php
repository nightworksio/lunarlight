<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Ical\Internal\Reader;
use Lunarlight\Ical\Internal\Writer;
use SensitiveParameter;

/**
 * A calendar: its own properties, such as who made it, and the events and other components it
 * holds. It reads and writes as the Rust crate `lunarlight-ical` does.
 */
final readonly class Calendar
{
    private function __construct(private Component $component) {}

    /**
     * A calendar to be written, made by `product`, its `PRODID`, which RFC 5545 asks to be unique to
     * the product and its maker, such as `-//Example//Shop//EN`. It says it is version 2.0, which
     * every calendar since RFC 2445 is.
     *
     * @throws PcreFailed
     */
    public static function new(#[SensitiveParameter] string $product): self
    {
        return new self(
            new Component(Reader::CALENDAR)
                ->withProperty(Property::raw('VERSION', '2.0'))
                ->withProperty(Property::text('PRODID', $product)),
        );
    }

    /**
     * The one calendar `bytes` holds, read within `limits`.
     *
     * @throws IcalError as {@see Calendar::readAll()}, and {@see Reason::Several} where the file holds
     *                   more than one calendar, on the line the second begins
     * @throws PcreFailed
     */
    public static function read(#[SensitiveParameter] string $bytes, Limits $limits = new Limits()): self
    {
        $calendars = self::readAll($bytes, $limits);

        return \count($calendars) === 1
            ? $calendars[0]
            : throw new IcalError(Reason::Several, $calendars[1]->component->line());
    }

    /**
     * Every calendar `bytes` holds, one after another as RFC 5545's stream writes them, read within
     * `limits`.
     *
     * @return non-empty-list<self>
     *
     * @throws IcalError which limit the file passed or what in it is not RFC 5545, and on which line
     * @throws PcreFailed
     */
    public static function readAll(#[SensitiveParameter] string $bytes, Limits $limits = new Limits()): array
    {
        $calendars = [];
        foreach (Reader::components($bytes, $limits) as $component) {
            $calendars[] = new self($component);
        }

        return $calendars;
    }

    /** The same calendar with `property` after its own properties, such as `METHOD` or `X-WR-CALNAME`. */
    public function withProperty(Property $property): self
    {
        return new self($this->component->withProperty($property));
    }

    /** The same calendar holding `component` after the components it holds. */
    public function withComponent(Component $component): self
    {
        return new self($this->component->withComponent($component));
    }

    /**
     * The same calendar holding `event` after the components it holds.
     *
     * @throws IcalError as {@see Event::toComponent()}
     * @throws PcreFailed
     */
    public function withEvent(Event $event): self
    {
        return $this->withComponent($event->toComponent());
    }

    /** The component it is, its properties and all it holds. */
    public function component(): Component
    {
        return $this->component;
    }

    /**
     * Each event it holds, in order.
     *
     * @return list<Event>
     *
     * @throws IcalError as {@see Event::read()}, for the first event that cannot be read
     * @throws PcreFailed
     */
    public function events(): array
    {
        return Lists::map(
            Event::read(...),
            array_values(Lists::filter(
                $this->component->components(),
                static fn(Component $component): bool => $component->name() === Event::NAME,
            )),
        );
    }

    /**
     * The file it is written as: content lines folded at 75 octets of UTF-8, each ended with `\r\n`.
     *
     * @throws IcalError {@see Reason::Name} where a name is not letters, digits and `-`, and
     *                   {@see Reason::Control} where a value written as it is holds a control character but
     *                   the tab
     * @throws PcreFailed
     */
    public function write(): string
    {
        return Writer::written($this->component);
    }

    /**
     * What its component's dump says: names and counts, never a value.
     *
     * @return array{component: Component}
     */
    public function __debugInfo(): array
    {
        return ['component' => $this->component];
    }
}
