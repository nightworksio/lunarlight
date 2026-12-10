<?php

declare(strict_types=1);

namespace Lunarlight\Cbor\Tests;

use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Item;
use Lunarlight\Cbor\Limits;
use Lunarlight\Cbor\Shape;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/cbor/`, whose shapes are written at the head of
 * `crates/lunarlight-cbor/tests/vectors.rs`. A case's kind is told by its directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'cbor';

    protected function answer(Input $input): array
    {
        $bytes = hex2bin($input->text('hex'));
        self::assertIsString($bytes);
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            if ($bounds->has('bytes')) {
                $limits = $limits->bytes($bounds->number('bytes'));
            }
            if ($bounds->has('depth')) {
                $limits = $limits->depth($bounds->number('depth'));
            }
            if ($bounds->has('items')) {
                $limits = $limits->items($bounds->number('items'));
            }
        }
        try {
            $document = match ($this->kind()) {
                'read' => Document::read($bytes, $limits),
                'prefix' => Document::readPrefix($bytes, $limits),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
            };
        } catch (CborError $refused) {
            return $refused->at === null
                ? ['error' => $refused->kind()]
                : ['error' => $refused->kind(), 'at' => $refused->at];
        }

        return ['ok' => ['value' => self::value($document->root()), 'length' => $document->length()]];
    }

    /** @return array<string, mixed> */
    private static function value(Item $item): array
    {
        return match ($item->shape()) {
            Shape::Integer => ['integer' => (string) $item->integer()],
            Shape::Bytes => ['bytes' => bin2hex((string) $item->bytes())],
            Shape::Text => ['text' => $item->text()],
            Shape::Array => ['array' => array_map(self::value(...), $item->array() ?? [])],
            Shape::Map => ['map' => array_map(
                static fn(array $pair): array => [self::value($pair[0]), self::value($pair[1])],
                $item->map()?->pairs() ?? [],
            )],
            Shape::Bool => ['bool' => $item->boolean()],
            Shape::Null => ['null' => true],
        };
    }
}
