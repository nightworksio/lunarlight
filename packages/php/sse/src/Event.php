<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One event as the stream dispatched it.
 *
 * An event carries whatever the server put in it, a token included, so its data is held in a
 * `SensitiveParameterValue` and read through {@see Event::data()}: dumping an event, `var_export`
 * and a cast to an array among the ways, shows how long the data is and never what it says.
 */
final readonly class Event
{
    private SensitiveParameterValue $data;

    /** @internal */
    public function __construct(
        /** What its last `event` field said, or `message` where none did or it said nothing. */
        public string $name,
        #[SensitiveParameter]
        string $data,
        /**
         * The last event id when it was dispatched, which an `id` field of this event or of any
         * before it set; null where none did, or the last set it to nothing.
         */
        #[SensitiveParameter]
        public ?string $id,
    ) {
        $this->data = new SensitiveParameterValue($data);
    }

    /** Each of its `data` lines, joined with `\n`. */
    public function data(): string
    {
        /** @var string */
        return $this->data->getValue();
    }

    /** @return array{name: string, id: ?string, data_bytes: int} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'id' => $this->id, 'data_bytes' => \strlen($this->data())];
    }
}
