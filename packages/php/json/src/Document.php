<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A text read as JSON: each of its values, where it stands, and each key an object has twice.
 *
 * A dump shows how long the text is and how many values it has, never what they say: the text and
 * its values are held in a `SensitiveParameterValue`, so neither `var_export`, a cast to an array
 * nor `json_encode` reads them, and a document is not serialised.
 */
final readonly class Document
{
    /** The text and its values, out of every dump's reach. */
    private SensitiveParameterValue $held;

    /**
     * @param list<Node> $values every value, in the order it starts in the text, the root first
     * @param list<array{array{int, int}, array{int, int}}> $duplicates
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $values,
        #[SensitiveParameter]
        public array $duplicates,
    ) {
        $this->held = new SensitiveParameterValue([$text, $values]);
    }

    /**
     * Every value, in the order it starts in the text, the root first.
     *
     * @return non-empty-list<Node>
     */
    public function values(): array
    {
        return $this->held()[1];
    }

    /** The value the text is. */
    public function root(): Node
    {
        return $this->values()[0];
    }

    /**
     * The value `pointer` names, where there is one: each token a key of an object, the last member
     * with it, or an index of an array, `0` or digits that do not start with `0`, as the Rust
     * crate's `Document::pointed` resolves one. Null where a token names nothing, `-` among them.
     */
    public function pointed(Pointer $pointer): ?Node
    {
        $node = $this->root();
        foreach ($pointer->tokens() as $token) {
            $node = match ($node->kind) {
                'object' => self::member($node, $token),
                'array' => preg_match('/\A(?:0|[1-9][0-9]*)\z/', $token) === 1
                    ? $node->children()[$token] ?? null
                    : null,
                default => null,
            };
            if ($node === null) {
                return null;
            }
        }

        return $node;
    }

    /**
     * What the text says, as a value: `null`, a bool, a string, a {@see JsonNumber}, a list, or a
     * {@see JsonObject}.
     *
     * @throws JsonError {@see Reason::Repeated} where an object has a key twice: some readers take
     *                   the first and others the last, so the text says two things
     */
    public function value(): mixed
    {
        if ($this->duplicates !== []) {
            throw new JsonError(Reason::Repeated, $this->held()[0], $this->duplicates[0][1][0]);
        }

        return $this->root()->value();
    }

    /** @return array{bytes: int, values: int} how long the text is and how many values it has, never what they say */
    public function __debugInfo(): array
    {
        [$text, $values] = $this->held();

        return ['bytes' => \strlen($text), 'values' => \count($values)];
    }

    /** The value of the last member of `object` with the key `key`. */
    private static function member(Node $object, #[SensitiveParameter] string $key): ?Node
    {
        $found = null;
        foreach ($object->children() as $member) {
            if ($member->key !== null && $member->key->name() === $key) {
                $found = $member;
            }
        }

        return $found;
    }

    /**
     * What {@see Document::$held} keeps: the text and its values.
     *
     * @return array{string, non-empty-list<Node>}
     */
    private function held(): array
    {
        /** @var array{string, non-empty-list<Node>} */
        return $this->held->getValue();
    }
}
