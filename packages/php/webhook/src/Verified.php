<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Native\Webhook\Verified as NativeVerified;
use SensitiveParameter;
use Throwable;

/** A delivery that is its vendor's. */
final readonly class Verified
{
    /** @internal {@see Verifier::verify()} answers it. */
    public function __construct(
        /** What the vendor proved. */
        public Proof $proof,
        /**
         * Which delivery it is, with its vendor's name in front: the id the vendor signed, or else a
         * digest of everything it signed. Nothing where nothing was signed.
         *
         * An id in a header that is not signed is never used, because a replay would simply carry
         * another.
         */
        #[SensitiveParameter]
        public ?string $id = null,
        /**
         * When the time the vendor signed stops being accepted: the signed time and the scheme's
         * tolerance after it. Nothing where no time is signed.
         *
         * A store that keeps deliveries elsewhere than through {@see Seen} keeps this one at least
         * that long, as {@see self::once()} does: before then, a replay is refused only by being
         * remembered.
         */
        public ?DateTimeImmutable $until = null,
        /** The extension's own, where it proved the delivery: it is asked what this one is asked. */
        private ?NativeVerified $native = null,
    ) {}

    /** @internal What the extension proved, as the package answers it. */
    public static function handed(NativeVerified $native): self
    {
        return new self($native->proof, $native->id, $native->until, $native);
    }

    /**
     * The delivery, unless `seen` was told of it before.
     *
     * It is remembered until `until`, and never for less long than its signed time is accepted. For
     * a vendor that signs no time, a captured delivery is refused for exactly as long as it is
     * remembered.
     *
     * A delivery is remembered before it is handled. A handler that fails has to try again on its
     * own: the vendor's next attempt is refused where its signed id, or all it signs, is the same.
     *
     * @throws Refused where the delivery was accepted before, where nothing says which delivery it is,
     *                 and where the store does not answer: a delivery that may be a replay is not
     *                 accepted
     */
    public function once(#[SensitiveParameter] Seen $seen, DateTimeInterface $until): self
    {
        if ($this->native !== null) {
            $this->native->once($seen, $until);

            return $this;
        }
        if ($this->id === null) {
            throw new Refused(Reason::Unidentified);
        }
        $until = DateTimeImmutable::createFromInterface($until);
        try {
            $new = $seen->insert($this->id, $this->until === null ? $until : max($this->until, $until));
        } catch (Throwable $failed) {
            throw Refused::unkept($failed);
        }

        return $new ? $this : throw new Refused(Reason::Replayed);
    }
}
