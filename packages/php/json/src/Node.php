<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A value of a document, and where it stands: its kind, the bytes from its first to past its last,
 * the path to it, the key of the member it is the value of, and, for a scalar, what it says.
 *
 * A dump shows its kind and its span alone: the path, what it says and its children are held in a
 * `SensitiveParameterValue` and read through their methods, so neither `var_export`, a cast to an
 * array nor `json_encode` reads them, and a node is not serialised.
 */
final readonly class Node
{
    /** The path, what it says and its children, out of every dump's reach. */
    private SensitiveParameterValue $held;

    /**
     * @param 'null'|'bool'|'number'|'string'|'array'|'object' $kind
     * @param array{int, int} $span
     * @param list<int|string> $path
     * @param string|bool|null $said what a string says, a number as it is written, or a bool
     * @param list<Node> $children its items or its members' values, in order
     * @param bool $shadowed whether a later member of its object has the same key, and hides it
     *
     * @internal
     */
    public function __construct(
        public string $kind,
        #[SensitiveParameter]
        public array $span,
        #[SensitiveParameter]
        array $path,
        public ?Key $key,
        #[SensitiveParameter]
        string|bool|null $said,
        #[SensitiveParameter]
        array $children,
        public bool $shadowed,
    ) {
        $this->held = new SensitiveParameterValue([$path, $said, $children]);
    }

    /**
     * The path to it from the root of its document: each key and index on the way.
     *
     * @return list<int|string>
     */
    public function path(): array
    {
        return $this->held()[0];
    }

    /**
     * What its key says, where it is the value of a member of an object, and nothing for an item of
     * a list or the document's own value: the name a member is looked up by.
     */
    public function name(): string
    {
        return $this->key?->name() ?? '';
    }

    /** What a string says, a number as it is written, or a bool; null for any other value. */
    public function said(): string|bool|null
    {
        return $this->held()[1];
    }

    /**
     * Its items or its members' values, in order; none for a scalar.
     *
     * @return list<Node>
     */
    public function children(): array
    {
        return $this->held()[2];
    }

    /** The pointer that names it, from the root of its document, as its path names it. */
    public function pointer(): Pointer
    {
        return Lists::reduce(
            $this->path(),
            static fn(
                Pointer $pointer,
                #[SensitiveParameter]
                int|string $step,
            ): Pointer => $pointer->child((string) $step),
            Pointer::root(),
        );
    }

    /**
     * What it says, as a value: `null`, a bool, a string, a {@see JsonNumber}, a list, or a
     * {@see JsonObject}, in which a key written twice holds the later value.
     */
    public function value(): mixed
    {
        return match ($this->kind) {
            'array' => array_map(static fn(self $item): mixed => $item->value(), $this->children()),
            'object' => new JsonObject(array_column(
                array_map(
                    static fn(self $member): array => [$member->name(), $member->value()],
                    $this->children(),
                ),
                1,
                0,
            )),
            'number' => new JsonNumber((string) $this->said()),
            default => $this->said(),
        };
    }

    /**
     * Its kind and its span, never what it says: a string of a token response is the token.
     *
     * @return array{kind: string, span: array{int, int}}
     */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind, 'span' => $this->span];
    }

    /**
     * What {@see Node::$held} keeps: the path, what it says and its children.
     *
     * @return array{list<int|string>, string|bool|null, list<Node>}
     */
    private function held(): array
    {
        /** @var array{list<int|string>, string|bool|null, list<Node>} */
        return $this->held->getValue();
    }
}
