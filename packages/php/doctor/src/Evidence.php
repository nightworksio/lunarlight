<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use Lunarlight\Bytes\Lists;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use Stringable;

/**
 * One thing a check saw that led to its finding: a setting and its value, a version, a path,
 * the answer a service gave.
 *
 * A doctor prints configuration, and configuration is where credentials live, so evidence is
 * the part of a report most likely to leak one. Its value is a {@see SecretText}, which keeps a
 * secret apart from the plain text around it, and no renderer asks one for its values. What
 * this cannot catch is a credential that is already plain text when the check holds it: a
 * check that reads one says which part is secret where it reads it.
 */
final readonly class Evidence implements JsonSerializable
{
    private function __construct(
        /** What was looked at, such as a setting's key or `version`. */
        public string $name,
        /** What it held, or null where no value was ever handed over. */
        public ?SecretText $value,
    ) {}

    /**
     * Evidence whose value a report prints, less the secrets in it: plain text as a string, a
     * credential as a {@see Secret}, and a value made of both as the {@see SecretText} that
     * keeps them apart.
     */
    public static function shown(string $name, #[SensitiveParameter] string|Secret|SecretText $value): self
    {
        return new self($name, SecretText::of($value));
    }

    /**
     * Evidence whose value is what it is as text: a count, a duration, a path. A value that
     * redacts itself when it is written as text is recorded redacted.
     */
    public static function displayed(string $name, Stringable|int|float|bool $value): self
    {
        return self::shown($name, match (true) {
            $value === true => 'true',
            $value === false => 'false',
            default => (string) $value,
        });
    }

    /** Evidence that a value is there, without the value: a credential that is set, a key that was read. */
    public static function withheld(string $name): self
    {
        return new self($name, null);
    }

    /**
     * Whether the whole value is withheld: none was handed over, or what was is made of secrets
     * and no plain text. This is what the JSON report writes null for.
     */
    public function isWithheld(): bool
    {
        if ($this->value === null) {
            return true;
        }
        $segments = $this->value->segments();
        $secret = Lists::any($segments, static fn(
            #[SensitiveParameter]
            string|Secret $segment,
        ): bool => $segment instanceof Secret);
        $text = static fn(
            #[SensitiveParameter]
            string|Secret $segment,
        ): bool => \is_string($segment) && $segment !== '';
        $plain = Lists::any($segments, $text);

        return $secret && !$plain;
    }

    /**
     * What a renderer for people prints as the value: the text with each secret redacted, or
     * `[REDACTED]` where there is none.
     */
    public function printed(): string
    {
        return $this->value === null ? Secret::REDACTED : (string) $this->value;
    }

    /** @return array{name: string, value: ?string} */
    public function jsonSerialize(): array
    {
        return ['name' => $this->name, 'value' => $this->isWithheld() ? null : $this->printed()];
    }
}
