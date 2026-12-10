<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use HashContext;
use SensitiveParameter;

/**
 * One SHA-256 of a named domain tag and a list of parts, each framed so that no two lists are the
 * same bytes, as the Rust crate's `Parts` takes it.
 *
 * A program that keeps a digest of several texts cannot hash them one after the other:
 * `['ab', 'c']` and `['a', 'bc']` would be the same bytes. So each part is written after its
 * length, as its {@see Framing} says, and the tag goes first, framed as a part is, so that a digest
 * of one kind of thing is never taken for another's with the same parts, and no tag runs on into
 * the first part. The parts are hashed as they come and never kept, and nothing of them is printed.
 */
final class Parts
{
    private readonly HashContext $hash;

    /**
     * A digest under `tag`, which names what is digested and the version of how, such as
     * `app/fingerprint/1`; under none where it is null, as {@see untagged} is.
     */
    public function __construct(private readonly Framing $framing, #[SensitiveParameter] ?string $tag)
    {
        $this->hash = hash_init('sha256');
        if ($tag !== null) {
            $this->part($tag);
        }
    }

    /**
     * A digest of the parts alone, under no tag: only for a program that keeps digests it took
     * before it named a tag, which cannot change. The list is still framed, but nothing tells such
     * a digest from another kind's of the same parts, so a new use names a tag.
     */
    public static function untagged(Framing $framing): self
    {
        return new self($framing, null);
    }

    /** Adds `part` after those before it, and answers this digest for the next. */
    public function part(#[SensitiveParameter] string $part): self
    {
        hash_update($this->hash, $this->framing->framed($part));

        return $this;
    }

    /** The SHA-256 of the tag and the parts as they were framed; more parts may follow it. */
    public function digest(): Digest
    {
        return Digest::fromBytes(hash_final(hash_copy($this->hash), true));
    }

    /** @return array{framing: Framing} */
    public function __debugInfo(): array
    {
        return ['framing' => $this->framing];
    }
}
