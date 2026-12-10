<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/** One DER element that was read: its tag, its content, and the whole of its encoding. */
final readonly class DerElement
{
    /**
     * @param int $tag the element's tag, as {@see Der::tag()} makes one
     * @param string $content the element's content, without its tag and its length
     * @param string $encoded the element as it is written, tag and length and content, which a
     *                        signature over it covers
     */
    public function __construct(
        public int $tag,
        #[SensitiveParameter]
        public string $content,
        #[SensitiveParameter]
        public string $encoded,
    ) {}
}
