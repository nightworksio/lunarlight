<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

/**
 * A GitLab section as it is read: its name, its entries in the order GitLab asks them, and its
 * entries by their pattern as GitLab writes it.
 *
 * @internal
 */
final class Kept
{
    /**
     * @var list<int> its entries, as indices into what is read, in the order GitLab asks them,
     *                those a later entry replaced among them
     */
    public array $order = [];

    /** @var array<string, int> its entries by their pattern as GitLab writes it */
    public array $patterns = [];

    public function __construct(public readonly string $name) {}
}
