<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use SensitiveParameter;

/** One line of a report: a check, named, and what it found. */
final readonly class Checked implements JsonSerializable
{
    /** @internal */
    public function __construct(
        /**
         * What names the check. A check that looks at several things of one kind answers once
         * for each, so an id may be in a report more than once.
         */
        #[SensitiveParameter]
        public string $id,
        /** What was checked, in a few words a person reads. */
        public string $title,
        public Finding $finding,
    ) {}

    /** @return array<string, mixed> */
    public function jsonSerialize(): array
    {
        return ['id' => $this->id, 'title' => $this->title, ...$this->finding->jsonSerialize()];
    }
}
