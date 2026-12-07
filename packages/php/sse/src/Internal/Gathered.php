<?php

declare(strict_types=1);

namespace Lunarlight\Sse\Internal;

use SensitiveParameter;

/**
 * What a parser holds of the stream: the start of a line, the event being gathered and the last
 * event id buffer. It is kept in a `SensitiveParameterValue`, so that no dump of a parser shows it.
 *
 * @internal
 */
final class Gathered
{
    /** The start of a line whose end has not arrived, or, while the stream opens, its first bytes. */
    public string $pending = '';

    /** The data buffer: each `data` value, and `\n` after each. */
    public string $data = '';

    /** The event type buffer. */
    public string $name = '';

    /** @param string $id the last event id buffer, which outlives the event that set it */
    public function __construct(#[SensitiveParameter] public string $id) {}
}
