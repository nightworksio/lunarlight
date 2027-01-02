<?php

// The values ext-lunarlight registers for `redact` that are learned while the process runs, as PHP
// declares them, for an analysis and for an editor, under `Lunarlight\Redact\`. What may hold a
// credential is behind a method. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Redact {
    use DateTimeInterface;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Psr\Clock\ClockInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Every value learned while the process runs, removed by each redactor it hands out from then on:
     * a token minted at run time, a secret read when it is first needed. A value is held until it
     * can no longer be valid, where a clock says when that is, and for as long as the process runs
     * where none does; however many there are, none is let go before its time, and past
     * {@see Learned::many()} that is said once by {@see Learned::crowded()}. A dump shows the fewest
     * characters it removes a value of, how many are many and whether it is told the time, and none
     * of the values. How the values are held is set before the first is learned, and refused after.
     */
    final class Learned
    {
        /** How long after its expiry a value is still held, in seconds, for a clock that runs behind. */
        public const int MARGIN = 600;

        /**
         * How long a value of no known expiry, known only by its sending, is held after it was last
         * sent, in seconds.
         */
        public const int RETAINED = 86400;

        /** How many values are many unless the caller says otherwise. */
        public const int MANY_VALUES = 4096;

        /**
         * Values learned for a redactor of `rules`, or of everything that ships where they are left
         * out, as a {@see Redactor} is made of them, none of them yet, each left alone where it is
         * shorter than `shortest` characters: a short value stands for every place its characters
         * are. It lets go of a value by PHP's clock once it can no longer be valid, as in every
         * language, unless it is given another clock, or none by {@see Learned::forGood()}.
         *
         * @throws ValueError where `shortest` is below 1, or where `rules` hand a value, which is a
         *                    redactor's alone
         */
        public function __construct(int $shortest, ?Rules $rules = null)
        {
        }

        /** @return array{shortest: int, many: int, timed: bool} */
        public function __debugInfo(): array
        {
        }

        /**
         * It, letting go of a value by `clock` once it can no longer be valid: {@see Learned::MARGIN}
         * after its expiry where it has one, and {@see Learned::RETAINED} after it was last sent where
         * it was only sent.
         *
         * @throws TypeError where `clock` is no clock
         * @throws ValueError once a value is learned
         */
        public function timed(Clock|ClockInterface $clock): static
        {
        }

        /**
         * It, without a clock, so no value is let go, whenever it expires.
         *
         * @throws ValueError once a value is learned
         */
        public function forGood(): static
        {
        }

        /**
         * It, holding a value `seconds` past its expiry.
         *
         * @throws ValueError where `seconds` is no length of time, one below none among them, and
         *                    once a value is learned
         */
        public function margin(float $seconds): static
        {
        }

        /**
         * It, holding a value that was only sent for `seconds` after it was last sent.
         *
         * @throws ValueError where `seconds` is no length of time, one below none among them, and
         *                    once a value is learned
         */
        public function retained(float $seconds): static
        {
        }

        /**
         * It, taking `many` values for many.
         *
         * @throws ValueError where `many` is below 1, and once a value is learned
         */
        public function crowdedPast(int $many): static
        {
        }

        /**
         * It, removing each value in every {@see Spelling} as well as as it is.
         *
         * @throws ValueError once a value is learned
         */
        public function spelled(): static
        {
        }

        /**
         * `secret` held for as long as the process runs, and each line of a value that spans lines on
         * its own as well. A secret that carries when it expires is held as
         * {@see Learned::keepUntil()} holds it.
         *
         * Every line of at least the shortest length is held, whatever it reads as. A secret that is
         * a whole document, such as a service account's JSON, makes each of its lines a known value,
         * among them lines such as `"type": "service_account",` that are no secret, and those are
         * removed from every text from then on. A caller that keeps such a document keeps the values
         * in it, the private key among them, rather than the document.
         *
         * @throws TypeError where its value is not UTF-8
         */
        public function keep(#[SensitiveParameter] Secret $secret): void
        {
        }

        /**
         * `secret`, which expires at `expires`, held until it can no longer be valid, and each of its
         * lines as well. Without a clock it is held for as long as the process runs.
         *
         * @throws TypeError where its value is not UTF-8
         */
        public function keepUntil(#[SensitiveParameter] Secret $secret, DateTimeInterface $expires): void
        {
        }

        /**
         * Every secret `text` carries held until it can no longer be valid: a URL or a header as it
         * was sent. One whose expiry is known is held as {@see Learned::keepUntil()} holds it, and any
         * other for {@see Learned::RETAINED} after it was last sent.
         *
         * @throws TypeError where a secret's value is not UTF-8
         */
        public function sent(#[SensitiveParameter] SecretText $text): void
        {
        }

        /** How many values are many: {@see Learned::MANY_VALUES}, or what {@see Learned::crowdedPast()} set. */
        public function many(): int
        {
        }

        /** How many values are held, where more are held than are many, told once each time it becomes so. */
        public function crowded(): ?int
        {
        }

        /**
         * A redactor of the rules and every value held now.
         *
         * @throws InvalidRule where the rules are none a redactor can be made of, or the values are too
         *                     many to be looked for at once: write nothing then
         */
        public function redactor(): Redactor
        {
        }

        /**
         * A gate for every value held now of at least the shortest length.
         *
         * @throws InvalidRule of kind `known` where they are too many to be looked for at once
         */
        public function gate(): Gate
        {
        }
    }
}
