<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Http\Unanswered;

/** One request, and what came of it. */
final readonly class Exchange
{
    public function __construct(
        public Asked $request,
        /** The response, or how far the request got that nothing answered. */
        public Answered|Unanswered $answer,
        /** How many milliseconds the answer took, where the recorder was told to keep that. */
        public ?int $latencyMs = null,
    ) {}

    /** Whether `other` is the same exchange, however long either took. */
    public function sameAs(self $other): bool
    {
        $answered = $this->answer instanceof Answered && $other->answer instanceof Answered
            ? $this->answer->sameAs($other->answer)
            : $this->answer === $other->answer;

        return $this->request->sameAs($other->request) && $answered;
    }
}
