<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * An element, with what is in it once it is read whole.
 *
 * @internal
 */
final class XmlElement
{
    /** @var list<XmlElement|XmlText> */
    public array $content = [];

    /**
     * @param list<XmlAttribute> $attributes
     * @param int $start the byte where its start tag starts
     */
    public function __construct(
        #[SensitiveParameter]
        public readonly string $local,
        #[SensitiveParameter]
        public readonly array $attributes,
        public readonly int $start,
    ) {}

    /** The first element in it of the name `name`. */
    public function child(string $name): ?self
    {
        foreach ($this->content as $node) {
            if ($node instanceof self && $node->local === $name) {
                return $node;
            }
        }

        return null;
    }

    /**
     * The elements in it of the name `name`, in order.
     *
     * @return list<self>
     */
    public function children(string $name): array
    {
        $found = [];
        foreach ($this->content as $node) {
            if ($node instanceof self && $node->local === $name) {
                $found[] = $node;
            }
        }

        return $found;
    }

    /**
     * The element `names` lead to, taking the first child of each name.
     */
    public function path(string ...$names): ?self
    {
        $found = $this;
        foreach ($names as $name) {
            $found = $found?->child($name);
        }

        return $found;
    }

    /** The text it holds itself, with its CDATA, and without that of the elements in it. */
    public function ownText(): string
    {
        $text = '';
        foreach ($this->content as $node) {
            if ($node instanceof XmlText) {
                $text .= $node->said;
            }
        }

        return $text;
    }

    /**
     * The text of the element `names` lead to, or nothing when there is no such element or it
     * holds nothing but white space.
     */
    public function stated(string ...$names): ?string
    {
        $found = $this->path(...$names);

        return $found === null ? null : Text::stated($found->ownText());
    }
}
