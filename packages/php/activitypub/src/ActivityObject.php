<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\Json\JsonObject;
use SensitiveParameter;

/**
 * What an activity is about: an id alone, or an object it carries, read one level deep, as an
 * `Undo` carries the `Follow` it undoes.
 */
final readonly class ActivityObject
{
    public function __construct(
        #[SensitiveParameter]
        public ?string $id = null,
        /** Its type, where it is carried and has one. */
        public ?string $kind = null,
        /** The actor it names, where it is carried and names one. */
        #[SensitiveParameter]
        public ?string $actor = null,
        /** The id of what it is about in turn, where it is carried and names one. */
        #[SensitiveParameter]
        public ?string $object = null,
    ) {}

    /** @internal */
    public static function read(#[SensitiveParameter] mixed $node): self
    {
        if (\is_string($node)) {
            return new self($node);
        }
        if (!$node instanceof JsonObject) {
            throw new ActivityPubError('shape');
        }

        return new self(
            Read::text($node, 'id'),
            Read::text($node, 'type'),
            Read::reference($node, 'actor'),
            Read::reference($node, 'object'),
        );
    }
}
