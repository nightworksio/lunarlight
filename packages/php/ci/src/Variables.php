<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use LogicException;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * The environment variables a CI set for a job, as the caller read them, as the Rust crate's
 * `Variables` holds them.
 *
 * Nothing here reads the environment: the caller hands it over, so a test, a replay or another
 * process's environment reads the same as the job's own. A variable set to nothing is taken as one
 * that is not set, as every CI here writes an empty value for one that does not apply. A job's
 * variables hold its tokens, so a dump shows their names and none of their values: they are kept in
 * a `SensitiveParameterValue`, which neither `var_export` nor a cast to an array reads into, and
 * they are not serialised.
 */
final readonly class Variables
{
    /** Each value by its name, out of every dump's reach. */
    private SensitiveParameterValue $variables;

    /**
     * @param array<array-key, string> $variables each value by its name, as `getenv()` answers:
     *                                            a name of digits is a key PHP holds as a number
     */
    public function __construct(#[SensitiveParameter] array $variables)
    {
        $this->variables = new SensitiveParameterValue($variables);
    }

    /** The value of the variable `name`, where it is set to something. */
    public function get(string $name): ?string
    {
        $value = $this->all()[$name] ?? '';

        return $value === '' ? null : $value;
    }

    /** @return array{names: list<string>} */
    public function __debugInfo(): array
    {
        return ['names' => array_map(strval(...), array_keys($this->all()))];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('the variables of a job are not serialised: they hold its tokens');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('the variables of a job are not unserialised: hand them to the constructor');
    }

    /** @return array<array-key, string> */
    private function all(): array
    {
        /** @var array<array-key, string> */
        return $this->variables->getValue();
    }
}
