<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use SensitiveParameter;

/**
 * The environment variables a CI set for a job, as the caller read them, as the Rust crate's
 * `Variables` holds them.
 *
 * Nothing here reads the environment: the caller hands it over, so a test, a replay or another
 * process's environment reads the same as the job's own. A variable set to nothing is taken as one
 * that is not set, as every CI here writes an empty value for one that does not apply. A job's
 * variables hold its tokens, so a dump shows their names and none of their values.
 */
final readonly class Variables
{
    /** @param array<string, string> $variables each value by its name */
    public function __construct(#[SensitiveParameter] private array $variables) {}

    /** The value of the variable `name`, where it is set to something. */
    public function get(string $name): ?string
    {
        $value = $this->variables[$name] ?? '';

        return $value === '' ? null : $value;
    }

    /** @return array{names: list<string>} */
    public function __debugInfo(): array
    {
        return ['names' => array_map(strval(...), array_keys($this->variables))];
    }
}
