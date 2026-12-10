<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use JsonSerializable;
use Lunarlight\Bytes\Text;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * One event Discord dispatched: its name, its sequence number and its data.
 *
 * The data is the JSON Discord wrote, as it wrote it. It holds whatever the event carries, an
 * interaction's token among it, so its string, its JSON and a dump of it show its length and never
 * what it says. It is held in a `SensitiveParameterValue`, which neither `var_export` nor a cast to
 * an array reads into, and a dispatch is not serialised.
 */
final readonly class Dispatch implements JsonSerializable, Stringable
{
    /** The data, out of every dump's reach. */
    private SensitiveParameterValue $data;

    /** @internal */
    public function __construct(
        private string $name,
        private ?int $sequence,
        #[SensitiveParameter]
        string $data,
    ) {
        $this->data = new SensitiveParameterValue($data);
    }

    /** The event's name, such as `READY` or `INTERACTION_CREATE`. */
    public function name(): string
    {
        return $this->name;
    }

    /** Its sequence number, where Discord gave one. */
    public function sequence(): ?int
    {
        return $this->sequence;
    }

    /** Its data, the JSON Discord wrote as `d`, or `null` where it wrote none. */
    public function data(): string
    {
        /** @var string */
        return $this->data->getValue();
    }

    /** It with its data shown by its length, as the crate's `Debug` writes it. */
    public function __toString(): string
    {
        $sequence = $this->sequence === null ? 'None' : "Some({$this->sequence})";

        return 'Dispatch { name: ' . Text::debugQuoted($this->name) . ", sequence: {$sequence}, data: "
            . \strlen($this->data()) . ' bytes }';
    }

    /**
     * It with its data shown by its length.
     *
     * @return array{name: string, sequence: ?int, data: string}
     */
    public function jsonSerialize(): array
    {
        return ['name' => $this->name, 'sequence' => $this->sequence, 'data' => \strlen($this->data()) . ' bytes'];
    }

    /**
     * It with its data shown by its length.
     *
     * @return array{name: string, sequence: ?int, data: string}
     */
    public function __debugInfo(): array
    {
        return $this->jsonSerialize();
    }
}
