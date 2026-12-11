<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits;
use Lunarlight\Json\NewValue;
use Lunarlight\Json\Node;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\PointerError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use stdClass;

/**
 * Each vector of `vectors/json/parse/`, `quoted/`, `pointer/` and `compact/`, answered as the Rust
 * crate's `tests/vectors.rs` describes them. The package reads JSON and writes a string, and does not
 * edit a document or write it canonically, so the vectors of `edit/` and `canonical/` are the
 * Rust crate's alone. It does not read a number as a span of time either, and passes over the
 * vectors of `duration/`, as a pure-PHP package takes no new part.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'json';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            static fn(string $case): bool => str_starts_with($case, 'parse/')
                || str_starts_with($case, 'quoted/')
                || str_starts_with($case, 'pointer/')
                || str_starts_with($case, 'compact/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    protected function answer(Input $input): array
    {
        if ($input->has('value')) {
            return ['ok' => self::written($input->any('value'))->compact()];
        }
        if ($input->has('quote')) {
            return ['ok' => Json::quoted($input->text('quote'))];
        }
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = new Limits()->bytes($bounds->number('bytes'))->depth($bounds->number('depth'));
        }
        if ($input->has('pointer') && !$input->has('text')) {
            try {
                $pointer = Pointer::parse($input->text('pointer'), $limits);
            } catch (PointerError $refused) {
                return ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]];
            }

            return ['ok' => ['tokens' => $pointer->tokens(), 'written' => $pointer->written()]];
        }
        if ($input->has('pointer')) {
            $pointed = Json::parse($input->text('text'), $limits)->pointed(Pointer::parse($input->text('pointer')));

            return ['ok' => $pointed?->span];
        }
        try {
            $document = Json::parse($input->text('text'), $limits);
        } catch (JsonError $error) {
            return ['error' => $error->kind];
        }

        return ['ok' => [
            'duplicates' => $document->duplicates,
            'values' => array_map(self::node(...), $document->values()),
        ]];
    }

    /**
     * A new value, as a vector writes one: JSON, but for a number, `{ "number" }`, an object,
     * `{ "object": [[key, value], …] }`, and a raw value, `{ "raw" }`.
     */
    private static function written(mixed $value): NewValue
    {
        if ($value instanceof stdClass) {
            $tagged = (array) $value;
            $tag = (string) array_key_first($tagged);
            $held = $tagged[$tag];

            return match ($tag) {
                'number' => NewValue::number(\is_string($held) ? $held : self::fail('a number is a string')),
                'raw' => NewValue::raw(\is_string($held) ? $held : self::fail('a raw value is a string')),
                default => NewValue::object(array_map(static function (mixed $member): array {
                    self::assertIsArray($member);
                    self::assertIsString($member[0]);

                    return [$member[0], self::written($member[1])];
                }, \is_array($held) ? array_values($held) : self::fail('an object is a list of members'))),
            };
        }

        return match (true) {
            \is_array($value) => NewValue::array(array_map(self::written(...), array_values($value))),
            $value === null => NewValue::null(),
            \is_bool($value) => NewValue::bool($value),
            \is_string($value) => NewValue::string($value),
            default => self::fail('a new value is never a bare number'),
        };
    }

    /** @return array<string, mixed> */
    private static function node(Node $node): array
    {
        $shown = ['kind' => $node->kind, 'path' => $node->path(), 'span' => $node->span];
        if ($node->key !== null) {
            $shown['key'] = ['name' => $node->key->name(), 'span' => $node->key->span];
        }
        if (!\in_array($node->kind, ['null', 'array', 'object'], true)) {
            $shown['value'] = $node->said();
        }
        if ($node->shadowed) {
            $shown['shadowed'] = true;
        }

        return $shown;
    }
}
