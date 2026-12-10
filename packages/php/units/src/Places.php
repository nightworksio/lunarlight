<?php

declare(strict_types=1);

namespace Lunarlight\Units;

/** How many places after the point a size is written with, from 0 to {@see Places::MOST}. */
final readonly class Places
{
    /**
     * The most places. Each decimal unit is a thousand of the one below it, so a fourth place says
     * what the next unit down says better; a binary one is near enough the same.
     */
    public const int MOST = 3;

    /** @param int<0, 3> $places */
    private function __construct(private int $places) {}

    /**
     * One place: enough to tell 1.4 GB from 1.5 GB, and a size whose point is how much room there is
     * reads no better to the byte.
     */
    public static function one(): self
    {
        return new self(1);
    }

    /** `places` places, where that is from 0 to {@see Places::MOST}; null otherwise. */
    public static function of(int $places): ?self
    {
        return $places >= 0 && $places <= self::MOST ? new self($places) : null;
    }

    /**
     * How many places.
     *
     * @return int<0, 3>
     */
    public function get(): int
    {
        return $this->places;
    }
}
