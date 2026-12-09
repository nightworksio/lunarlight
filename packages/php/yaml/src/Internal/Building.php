<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Document;
use Lunarlight\Yaml\Reason;
use SensitiveParameter;

/**
 * One document while it is read.
 *
 * @internal
 */
final class Building
{
    /** @var int<0, max> how many values are written */
    public int $length = 0;

    /** @var list<Open> */
    public array $open = [];

    /**
     * Each anchor whose value is complete, by the parser's number for it. An anchor set again has
     * a new number, so an alias names the value its name was last on.
     *
     * @var array<int, Anchored>
     */
    public array $anchors = [];

    /** The document's own value, which every document puts: one that says nothing is a null. */
    public Stored $root;

    public function __construct()
    {
        $this->root = new Stored(0);
    }

    public function finish(): Document
    {
        return new Document($this->root, $this->length);
    }

    /**
     * The value the anchor of number `anchor` is on. An anchor is known once its value is
     * complete. One that is on a sequence or a mapping still open names a value the alias is
     * inside. Any other is an anchor of an earlier document, which the parser numbers on and YAML
     * ends with its document.
     */
    public function anchored(int $anchor): Anchored|Reason
    {
        if (isset($this->anchors[$anchor])) {
            return $this->anchors[$anchor];
        }
        foreach ($this->open as $open) {
            if ($open->anchor === $anchor) {
                return Reason::Alias;
            }
        }

        return Reason::Syntax;
    }

    /** The innermost mapping, where the next node is a key of it. */
    public function awaitingKey(): ?Open
    {
        $last = $this->innermost();

        return $last !== null && $last->keyNext ? $last : null;
    }

    /** The innermost sequence or mapping, where one is open. */
    public function innermost(): ?Open
    {
        return $this->open[\count($this->open) - 1] ?? null;
    }

    /**
     * A new value at `at`.
     *
     * @param 'null'|'bool'|'integer'|'float'|'string' $kind
     */
    public function node(int $at, string $kind, #[SensitiveParameter] bool|int|float|string|null $value): Stored
    {
        ++$this->length;

        return new Stored($at, $kind, $value);
    }

    /**
     * Puts the value `node` where the text stands: as the next item of the innermost sequence, as
     * the value of the innermost mapping's key, or as the document's own.
     */
    public function put(Stored $node): void
    {
        $last = $this->innermost();
        if ($last === null) {
            $this->root = $node;
        } elseif ($last->sequence) {
            $last->items[] = $node;
        } else {
            // A mapping is put a value only once its key is read.
            $last->members[$last->key] = new Member($last->key, $last->keyAt, $node);
            $last->keyNext = true;
        }
    }
}
