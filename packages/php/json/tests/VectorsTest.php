<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits;
use Lunarlight\Json\Node;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\PointerError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;

/**
 * Each vector of `vectors/json/parse/`, `quoted/` and `pointer/`, answered as the Rust crate's
 * `tests/vectors.rs` describes them. The package reads JSON and writes a string, and does not
 * edit a document or write it canonically, so the vectors of `edit/` and `canonical/` are the
 * Rust crate's alone.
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
                || str_starts_with($case, 'pointer/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    protected function answer(Input $input): array
    {
        if ($input->has('quote')) {
            return ['ok' => Json::quoted($input->text('quote'))];
        }
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = new Limits($bounds->number('bytes'), $bounds->number('depth'));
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
