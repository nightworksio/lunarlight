<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Countable;
use Lunarlight\Yaml\Internal\Stored;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One YAML document, read.
 *
 * A sequence or a mapping names the values it holds. An alias is no value of its own: where one
 * is written, the sequence or mapping holds the value the alias names, the same one its anchor is
 * on. So a document takes the memory its text does however its aliases multiply. What it holds is
 * kept in a `SensitiveParameterValue`: a dump, `var_export` or a cast to an array shows how many
 * values it has and never what they say.
 */
final readonly class Document implements Countable
{
    private SensitiveParameterValue $root;

    /**
     * @param int<0, max> $length
     *
     * @internal
     */
    public function __construct(#[SensitiveParameter] Stored $root, private int $length)
    {
        $this->root = new SensitiveParameterValue($root);
    }

    /** The document's own value. */
    public function root(): Node
    {
        /** @var Stored $root */
        $root = $this->root->getValue();

        return new Node($root);
    }

    /**
     * How many values are written in the document. An alias writes none, and neither does a key.
     * No document that was read has none: one that says nothing is a null.
     *
     * @return int<0, max>
     */
    public function count(): int
    {
        return $this->length;
    }

    /** @return array{values: int} */
    public function __debugInfo(): array
    {
        return ['values' => $this->length];
    }
}
