<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

/**
 * Whether a breaker lets a request go, and until when it does not, with the breaker as it is after
 * it was asked: a trial it let through holds it. The admission is handed back to
 * {@see Breaker::settle()} with the request's outcome, which is how a late answer is told from the
 * trial's.
 */
final readonly class Admission
{
    /** @internal made by {@see Breaker::admit()} alone */
    public function __construct(
        /** Which way it went. */
        public AdmissionKind $kind,
        /**
         * When a trial stops holding the breaker, where it let one through, and where it refused,
         * when to ask again: when the pause or the trial's hold ends, in milliseconds since 1970.
         * Null where the breaker is closed.
         */
        public ?int $until,
        /** The breaker after it was asked, to be kept. */
        public Breaker $breaker,
    ) {}

    /** Whether the request may go. */
    public function admitted(): bool
    {
        return $this->kind === AdmissionKind::Closed || $this->kind === AdmissionKind::Trial;
    }
}
