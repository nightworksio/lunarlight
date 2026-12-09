<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Closure;
use SensitiveParameter;

/**
 * The options a function is asked for with, and what is wrong with them.
 *
 * @internal
 */
final class Asked
{
    /** @var list<string> */
    public array $errors = [];

    /** @param array<string, string> $options */
    public function __construct(#[SensitiveParameter] public array $options = []) {}

    /**
     * An option, when `read` knows its value, in a list of one. Another value is an error, and
     * the option is as if it was not there.
     *
     * @template T
     *
     * @param Closure(string): ?array{T} $read the value in a list of one, or nothing for one it does not know
     *
     * @return ?array{T}
     */
    public function take(string $name, Closure $read): ?array
    {
        if (!isset($this->options[$name])) {
            return null;
        }
        $value = $read($this->options[$name]);
        if ($value === null) {
            unset($this->options[$name]);
            $this->errors[] = 'bad_option';
        }

        return $value;
    }

    /**
     * An option that is one of `known`, by its name.
     *
     * @template T
     *
     * @param array<string, T> $known
     *
     * @return ?array{T}
     */
    public function pick(string $name, #[SensitiveParameter] array $known): ?array
    {
        return $this->take(
            $name,
            static fn(
                #[SensitiveParameter]
                string $value,
            ): ?array => \array_key_exists($value, $known) ? [$known[$value]] : null,
        );
    }
}
