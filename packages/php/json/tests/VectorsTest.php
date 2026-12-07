<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits;
use Lunarlight\Json\Node;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;

/**
 * Each vector of `vectors/json/parse/`, answered as the Rust crate's `tests/vectors.rs` describes
 * them. The package reads JSON and does not edit it or write it canonically, so the vectors of
 * `edit/` and `canonical/` are the Rust crate's alone.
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
            static fn(string $case): bool => str_starts_with($case, 'parse/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    protected function answer(Input $input): array
    {
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = new Limits($bounds->number('bytes'), $bounds->number('depth'));
        }
        try {
            $document = Json::parse($input->text('text'), $limits);
        } catch (JsonError $error) {
            return ['error' => $error->kind];
        }

        return ['ok' => [
            'duplicates' => $document->duplicates,
            'values' => array_map(self::node(...), $document->values),
        ]];
    }

    /** @return array<string, mixed> */
    private static function node(Node $node): array
    {
        $shown = ['kind' => $node->kind, 'path' => $node->path, 'span' => $node->span];
        if ($node->key !== null) {
            $shown['key'] = ['name' => $node->key->name, 'span' => $node->key->span];
        }
        if (!\in_array($node->kind, ['null', 'array', 'object'], true)) {
            $shown['value'] = $node->said;
        }
        if ($node->shadowed) {
            $shown['shadowed'] = true;
        }

        return $shown;
    }
}
