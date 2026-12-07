<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** Who wrote or committed a commit, as git records them. */
final readonly class Person
{
    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        private string $name,
        #[SensitiveParameter]
        private string $email,
        private ?Moment $at,
    ) {}

    /** Their name. */
    public function name(): string
    {
        return $this->name;
    }

    /** Their email address, as git records it. */
    public function email(): string
    {
        return $this->email;
    }

    /** When they wrote or committed it, where the forge says. */
    public function at(): ?Moment
    {
        return $this->at;
    }
}
