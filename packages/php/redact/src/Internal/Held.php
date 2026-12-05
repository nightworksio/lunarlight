<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

/**
 * What a stream has of a text that nothing has redacted yet.
 *
 * A stream keeps it in a `SensitiveParameterValue`, so that nothing shows it.
 *
 * @internal
 */
final class Held
{
    /** What has arrived and is not yet answered for. */
    public string $text = '';

    /** How much of the front of it a marker already written stands for. */
    public int $covered = 0;

    /** Whether it starts within a line that is too long. */
    public bool $overlong = false;

    /**
     * How much of the front of it is known to be one line, so that a line in many pieces is
     * not read again for each of them.
     */
    public int $unbroken = 0;

    /** What the line before it left to it. */
    public Carried $carried;

    public function __construct()
    {
        $this->carried = new Carried();
    }

    /** Forgets the first `length` bytes. */
    public function drop(int $length): void
    {
        $this->text = substr($this->text, $length);
        $this->unbroken = max(0, $this->unbroken - $length);
    }
}
