<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Read;
use SensitiveParameter;

/** An activity: its type, its own id where it has one, the actor that sends it, and what it is about. */
final readonly class Activity
{
    public function __construct(
        /** Its type, such as `Create`, `Follow` or `Undo`. */
        public string $kind,
        #[SensitiveParameter]
        public ?string $id,
        /** The id of the actor that sends it. */
        #[SensitiveParameter]
        public string $actor,
        public ?ActivityObject $object,
    ) {}

    /**
     * The activity `body` is, read within `rules`. Its actor and its id are taken only as
     * strings: an activity whose actor is an object carries a description of that actor, which no
     * signature over the activity makes true.
     */
    public static function read(#[SensitiveParameter] string $body, Rules $rules = new Rules()): self
    {
        $root = Read::streams($body, $rules);
        $kind = Read::required($root, 'type');
        $id = Read::text($root, 'id');
        $actor = Read::required($root, 'actor');
        $object = Read::member($root, 'object');

        return new self($kind, $id, $actor, $object === null ? null : ActivityObject::read($object));
    }
}
