<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Cassette\Ids;
use SensitiveParameter;

/**
 * The ids of one cassette, and the number each was given.
 *
 * @internal
 */
final class Given
{
    /** @var array<string, int> */
    private array $numbers = [];

    /** @param list<string> $kept the numbers the caller chose, which are no ids of the service */
    public function __construct(
        private readonly Ids $ids,
        #[SensitiveParameter]
        private readonly array $kept,
    ) {}

    /** `text` with each id renumbered. */
    public function renumbered(#[SensitiveParameter] string $text): string
    {
        $written = '';
        $rest = $text;
        while (($at = strcspn($rest, '0123456789')) < \strlen($rest)) {
            $before = substr($rest, 0, $at);
            $from = substr($rest, $at);
            // `%20` before an id is a space, and no part of it.
            $space = self::encoded($before, $from);
            $from = substr($from, \strlen($space));
            $run = substr($from, 0, strspn($from, '0123456789'));
            $written .= $before . $space . $this->number($run);
            $rest = substr($from, \strlen($run));
        }

        return $written . $rest;
    }

    private function number(#[SensitiveParameter] string $run): string
    {
        $length = \strlen($run);
        if ($length < $this->ids->shortest || $length > $this->ids->longest || \in_array($run, $this->kept, true)) {
            return $run;
        }
        $this->numbers["#{$run}"] ??= $this->ids->first + \count($this->numbers);

        return (string) $this->numbers["#{$run}"];
    }

    /**
     * What of `from`, which starts with a digit and follows `before`, belongs to a byte that is
     * written as `%20` or `%e5`. The part is taken only where it is whole characters of ASCII.
     */
    private static function encoded(#[SensitiveParameter] string $before, #[SensitiveParameter] string $from): string
    {
        // An escape is `%` and two digits, so as many as are left of it follow what is before.
        if (preg_match('/%[0-9A-Fa-f]?\z/', $before, $opened) !== 1) {
            return '';
        }
        $length = 3 - \strlen($opened[0]);
        $part = substr($from, 0, $length);

        return \strlen($part) === $length && preg_match('/\A[\x00-\x7F]*\z/', $part) === 1 ? $part : '';
    }
}
