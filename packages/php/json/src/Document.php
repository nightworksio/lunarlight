<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;

/** A text read as JSON: each of its values, where it stands, and each key an object has twice. */
final readonly class Document
{
    /**
     * @param list<Node> $values every value, in the order it starts in the text, the root first
     * @param list<array{array{int, int}, array{int, int}}> $duplicates
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        private string $text,
        #[SensitiveParameter]
        public array $values,
        #[SensitiveParameter]
        public array $duplicates,
    ) {}

    /** The value the text is. */
    public function root(): Node
    {
        return $this->values[0];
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
                    ? $node->children[$token] ?? null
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
            throw new JsonError(Reason::Repeated, $this->text, $this->duplicates[0][1][0]);
        }

        return $this->root()->value();
    }

    /** @return array{bytes: int, values: int} how long the text is and how many values it has, never what they say */
    public function __debugInfo(): array
    {
        return ['bytes' => \strlen($this->text), 'values' => \count($this->values)];
    }

    /** The value of the last member of `object` with the key `key`. */
    private static function member(Node $object, #[SensitiveParameter] string $key): ?Node
    {
        $found = null;
        foreach ($object->children as $member) {
            if ($member->key !== null && $member->key->name === $key) {
                $found = $member;
            }
        }

        return $found;
    }
}
