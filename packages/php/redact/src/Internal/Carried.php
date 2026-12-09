<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

/**
 * What a line leaves to the next one, which is all that is remembered of it.
 *
 * @internal
 */
final class Carried
{
    /** The private key that has begun and not ended, as {@see KeyLines} has it. */
    public ?int $open = null;

    /**
     * The key whose value is the lines below it, and how far it is from the margin. The
     * value is further.
     *
     * @var ?array{int, int}
     */
    public ?array $below = null;

    /**
     * @param bool $again Whether the text was read before. A key at the margin was at the
     *                    margin then, and what is read again may start within a line.
     */
    public function __construct(public readonly bool $again = false) {}

    /** Whether a private key is open, which the next line may go on. */
    public function keepsKey(): bool
    {
        return $this->open !== null;
    }

    /** Forgets what the lines before have left. */
    public function forget(): void
    {
        $this->open = $this->below = null;
    }
}
