<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\ActivityPub\Internal\Write;
use Lunarlight\Json\JsonObject;
use SensitiveParameter;

/** A link of a JRD. */
final readonly class Link
{
    /** A link of relation `rel`, with no type, target or template unless they are given. */
    public function __construct(
        #[SensitiveParameter]
        public string $rel,
        /** Its target's media type, where it names one. */
        public ?string $kind = null,
        /** Its target, where it has one. */
        #[SensitiveParameter]
        public ?string $href = null,
        /** Its URI template, as a subscribe link writes where to follow from, where it has one. */
        #[SensitiveParameter]
        public ?string $template = null,
    ) {}

    /** The link, its target of media type `kind`. */
    public function typed(string $kind): self
    {
        return new self($this->rel, $kind, $this->href, $this->template);
    }

    /** The link, to `href`. */
    public function to(#[SensitiveParameter] string $href): self
    {
        return new self($this->rel, $this->kind, $href, $this->template);
    }

    /** The link, with the URI template `template`. */
    public function templated(#[SensitiveParameter] string $template): self
    {
        return new self($this->rel, $this->kind, $this->href, $template);
    }

    /** @internal */
    public static function read(#[SensitiveParameter] mixed $node): self
    {
        if (!$node instanceof JsonObject) {
            throw new ActivityPubError('shape');
        }

        return new self(
            Read::required($node, 'rel'),
            Read::text($node, 'type'),
            Read::text($node, 'href'),
            Read::text($node, 'template'),
        );
    }

    /**
     * The link as JSON text, its members in the order RFC 7033 lists them, its template last.
     *
     * @internal
     */
    public function json(): string
    {
        return Write::object([
            ['rel', Write::string($this->rel)],
            ['type', Write::maybe($this->kind)],
            ['href', Write::maybe($this->href)],
            ['template', Write::maybe($this->template)],
        ]);
    }
}
