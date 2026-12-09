<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use SensitiveParameter;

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

    /**
     * Where its last line begins: just past its break, or at nothing when it has none. Kept
     * as pieces come, so that a long last line is not looked through again for each piece
     * of it.
     */
    public int $broken = 0;

    /**
     * Where the last letting go was held back to, and from where, so that the lines of a
     * body are read back once for each line and not for each piece.
     *
     * @var ?array{int, int}
     */
    public ?array $hold = null;

    /** What the line before it left to it. */
    public Carried $carried;

    /**
     * What the last line each reading after the first read left to the next, in turn.
     *
     * @var list<Carried>
     */
    public array $again = [];

    public function __construct()
    {
        $this->carried = new Carried();
        $this->afresh();
    }

    /** Each reading after the first as it starts a text. */
    public function afresh(): void
    {
        $this->again = [];
        for ($before = 1; $before <= Rules::READINGS; ++$before) {
            $this->again[] = new Carried(true);
        }
    }

    /** Takes the next `piece`. */
    public function add(#[SensitiveParameter] string $piece): void
    {
        $last = \strlen(rtrim($piece, Scan::NO_BREAK));
        if ($last > 0) {
            $this->broken = \strlen($this->text) + $last;
        }
        $this->text .= $piece;
    }

    /** Forgets the first `length` bytes. */
    public function drop(int $length): void
    {
        $this->text = substr($this->text, $length);
        $this->unbroken = max(0, $this->unbroken - $length);
        $this->broken = max(0, $this->broken - $length);
        $this->hold = null;
    }
}
