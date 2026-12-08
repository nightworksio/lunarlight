<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Secret\SecretText;

/**
 * What a dialogue asks for next: one of {@see Step::receive()}, {@see Step::send()},
 * {@see Step::startTls()} and {@see Step::quit()}, told apart by {@see Step::$next}.
 */
final readonly class Step
{
    private function __construct(
        /** What to do. */
        public Next $next,
        /**
         * For {@see Next::Send}, the bytes to write. A line that carries a credential holds it as
         * a secret, so dumping this step shows none: the bytes leave through
         * {@see SecretText::expose()}.
         */
        public ?SecretText $line = null,
        /** For {@see Next::Quit}, the server's last reply to what was asked, where it was done. */
        public ?Reply $reply = null,
        /** For {@see Next::Quit}, why it was not done. */
        public ?MailError $error = null,
    ) {}

    /** @internal */
    public static function receive(): self
    {
        return new self(Next::Receive);
    }

    /** @internal */
    public static function send(SecretText $line): self
    {
        return new self(Next::Send, line: $line);
    }

    /** @internal */
    public static function startTls(): self
    {
        return new self(Next::StartTls);
    }

    /** @internal */
    public static function quit(Reply|MailError $outcome): self
    {
        return $outcome instanceof Reply
            ? new self(Next::Quit, reply: $outcome)
            : new self(Next::Quit, error: $outcome);
    }
}
