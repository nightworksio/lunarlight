<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use Closure;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\TagError;
use SensitiveParameter;

/**
 * The subtags of a text, read by the grammar of RFC 5646 (2.1) from the first to the last.
 *
 * @internal
 */
final class Subtags
{
    private int $at = 0;

    private function __construct(#[SensitiveParameter] private readonly string $text) {}

    /**
     * Where each part of `text` starts: the extended language, the script, the region, the
     * variants, the extensions and what is for private use.
     *
     * @return array{int, int, int, int, int, int}
     *
     * @throws TagError where it is not a language tag
     */
    public static function starts(#[SensitiveParameter] string $text): array
    {
        $reader = new self($text);
        $starts = [0, 0, 0, 0, 0, 0];
        $language = $reader->take(static fn(
            #[SensitiveParameter]
            string $subtag,
        ): bool => self::letters($subtag) && \strlen($subtag) >= 2);
        if ($language !== null) {
            $starts[0] = $reader->at;
            if (\strlen($language) <= 3) {
                for ($extlang = 0; $extlang < 3; $extlang++) {
                    $reader->take(static fn(
                        #[SensitiveParameter]
                        string $subtag,
                    ): bool => self::letters($subtag) && \strlen($subtag) === 3);
                }
            }
            $starts[1] = $reader->at;
            $reader->take(static fn(
                #[SensitiveParameter]
                string $subtag,
            ): bool => self::letters($subtag) && \strlen($subtag) === 4);
            $starts[2] = $reader->at;
            $reader->take(self::region(...));
            $starts[3] = $reader->at;
            $seen = [];
            while (($variant = $reader->take(self::variant(...))) !== null) {
                self::once($seen, $variant);
            }
            $starts[4] = $reader->at;
            $extension = static fn(
                #[SensitiveParameter]
                string $subtag,
            ): bool => self::singleton($subtag) && !self::private($subtag);
            while (($singleton = $reader->take($extension)) !== null) {
                self::once($seen, $singleton);
                $reader->contents($singleton, 2);
            }
            $starts[5] = $reader->at;
        }
        $private = $reader->take(self::private(...));
        if ($private !== null) {
            $reader->contents($private, 1);
        }
        $left = $reader->next();
        if ($left !== null) {
            throw new TagError(Fault::Malformed, $left);
        }

        return $starts;
    }

    /**
     * `text` in the case RFC 5646 (2.1.1) recommends: a script as `Latn`, a region as `NL`, and the rest in lower case.
     */
    public static function cased(#[SensitiveParameter] string $text): string
    {
        $opened = false;
        $cased = [];
        foreach (explode('-', $text) as $at => $subtag) {
            $opened = $opened || self::singleton($subtag);
            $cased[] = match (true) {
                $at === 0 || $opened => strtolower($subtag),
                \strlen($subtag) === 2 => strtoupper($subtag),
                \strlen($subtag) === 4 => ucfirst(strtolower($subtag)),
                default => strtolower($subtag),
            };
        }

        return implode('-', $cased);
    }

    /** Letters alone, and not more than any subtag has. */
    public static function letters(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^[A-Za-z]{0,8}$/D', $subtag) === 1;
    }

    public static function alphanumeric(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^[A-Za-z0-9]*$/D', $subtag) === 1;
    }

    /** Whether `subtag` is the letter or digit that opens an extension or what is for private use. */
    public static function singleton(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^[A-Za-z0-9]$/D', $subtag) === 1;
    }

    public static function region(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^(?:[A-Za-z]{2}|[0-9]{3})$/D', $subtag) === 1;
    }

    public static function variant(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^(?:[0-9][A-Za-z0-9]{3}|[A-Za-z0-9]{5,8})$/D', $subtag) === 1;
    }

    private static function private(#[SensitiveParameter] string $subtag): bool
    {
        return strtolower($subtag) === 'x';
    }

    /**
     * Refuses a second `subtag`: which of the two is meant cannot be told.
     *
     * @param list<string> $seen
     */
    private static function once(#[SensitiveParameter] array &$seen, #[SensitiveParameter] string $subtag): void
    {
        $subtag = strtolower($subtag);
        if (\in_array($subtag, $seen, true)) {
            throw new TagError(Fault::Repeated, $subtag);
        }
        $seen[] = $subtag;
    }

    /**
     * The next subtag, where it is `wanted` there, which it then passes over.
     *
     * @param Closure(string): bool $wanted
     *
     * @phpstan-impure
     */
    private function take(Closure $wanted): ?string
    {
        $subtag = $this->next();
        if ($subtag === null || !$wanted($subtag)) {
            return null;
        }
        $this->at += \strlen($subtag) + 1;

        return $subtag;
    }

    /**
     * Subtags of `shortest` to eight characters for as long as there are any: what an
     * extension's letter, or the `x` of private use, must have after it.
     */
    private function contents(#[SensitiveParameter] string $of, int $shortest): void
    {
        $content = static fn(
            #[SensitiveParameter]
            string $subtag,
        ): bool => self::alphanumeric($subtag)
            && \strlen($subtag) >= $shortest
            && \strlen($subtag) <= 8;
        if ($this->take($content) === null) {
            throw new TagError(Fault::Malformed, $of);
        }
        do {
            $taken = $this->take($content);
        } while ($taken !== null);
    }

    private function next(): ?string
    {
        return $this->at > \strlen($this->text) ? null : explode('-', substr($this->text, $this->at))[0];
    }
}
