<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Text as Unicode;
use SensitiveParameter;

/**
 * The columns of a CSV by their names, as they are matched.
 *
 * @internal
 */
final readonly class NamedColumns
{
    /** @param list<string> $names */
    public function __construct(#[SensitiveParameter] private array $names) {}

    /** A header as it is matched: without its white space, and in small letters. */
    public static function normal(#[SensitiveParameter] string $header): string
    {
        return Text::lower(implode('', Unicode::words($header)));
    }

    public function find(string $name): ?int
    {
        $at = array_search(self::normal($name), $this->names, true);

        return $at === false ? null : $at;
    }

    public function index(string $name): int
    {
        return $this->find($name) ?? throw Refused::missingColumn($name);
    }

    public function optional(?string $name): ?int
    {
        return $name === null ? null : $this->index($name);
    }

    public function doubled(): bool
    {
        $named = array_values(array_filter($this->names, static fn(string $name): bool => $name !== ''));

        return \count(array_unique($named)) !== \count($named);
    }
}
