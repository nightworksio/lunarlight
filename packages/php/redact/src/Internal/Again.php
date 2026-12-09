<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

/**
 * A reading after the first, which reads what the reading before it wrote.
 *
 * The whole text is read again from end to end, so a private key that only a later reading
 * finds goes on into the lines after it, as far as they read as its lines. A stream does the
 * same by reading again a line of what was written only once the line has ended, and
 * handing what it left to the next one.
 *
 * A stream keeps it within a `SensitiveParameterValue`, so that nothing shows it.
 *
 * @internal
 */
final class Again
{
    /** The line of what the reading before wrote that has not ended. */
    public string $unended = '';

    /** @param Carried $carried what the lines read so far left to the next */
    public function __construct(public Carried $carried) {}

    /** Whether it holds something that what is still to come is read with. */
    public function holds(): bool
    {
        return $this->unended !== '' || $this->carried->keepsKey();
    }
}
