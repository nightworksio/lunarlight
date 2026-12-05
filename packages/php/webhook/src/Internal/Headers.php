<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use SensitiveParameter;

/**
 * The headers of a delivery, as PSR-7, Symfony, Laravel and `getallheaders()` hand them over.
 *
 * @internal
 */
final class Headers
{
    /**
     * Every value of the header `name`, in the order they were sent.
     *
     * @param array<array<?string>|string> $headers
     *
     * @return list<string>
     */
    public static function all(#[SensitiveParameter] array $headers, string $name): array
    {
        $all = [];
        $name = strtolower($name);
        foreach ($headers as $held => $values) {
            if (strtolower((string) $held) === $name) {
                foreach ((array) $values as $value) {
                    $all[] = (string) $value;
                }
            }
        }

        return $all;
    }

    /**
     * The one value of the header `name`, or nothing where it is not there.
     *
     * @param array<array<?string>|string> $headers
     *
     * @throws Refused where it was sent more than once
     */
    public static function maybe(#[SensitiveParameter] array $headers, string $name): ?string
    {
        $all = self::all($headers, $name);

        return \count($all) > 1 ? throw new Refused(Reason::Repeated, $name) : $all[0] ?? null;
    }

    /**
     * The one value of the header `name`.
     *
     * @param array<array<?string>|string> $headers
     *
     * @throws Refused where there is none, or more than one
     */
    public static function one(#[SensitiveParameter] array $headers, string $name): string
    {
        return self::maybe($headers, $name) ?? throw new Refused(Reason::Missing, $name);
    }
}
