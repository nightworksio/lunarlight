<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use Stringable;

/** One way an index may not take the place of the published one, and the code it is about. */
final readonly class Refusal implements Stringable
{
    /** @internal */
    public function __construct(
        public Reason $reason,
        public string $code,
    ) {}

    /** @internal How a published code may not become what it is `now`, if it may not. */
    public static function of(Code $was, ?Code $now): ?self
    {
        if ($now === null) {
            return new self(Reason::Removed, $was->code);
        }
        if ($was->retired !== null && $now->retired === null) {
            return new self(Reason::Revived, $was->code);
        }

        return $was->title !== $now->title && $was->docs !== $now->docs ? new self(Reason::Reused, $was->code) : null;
    }

    public function __toString(): string
    {
        $code = $this->code;

        return match ($this->reason) {
            Reason::Removed => "{$code} was published and is gone; declare it again, and say when it was retired",
            Reason::Revived => "{$code} was retired and is raised again; give the problem a code of its own",
            Reason::Reused => "{$code} has another title and other docs than were published;"
                . ' give a new problem a code of its own, or reword one at a time',
            Reason::Twice => "{$code} is declared more than once; give each problem a code of its own",
            Reason::Unexplained => (new Unexplained($code))->getMessage(),
        };
    }
}
