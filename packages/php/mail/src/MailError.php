<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use RuntimeException;
use SensitiveParameter;

/**
 * Why an address, a message or an SMTP dialogue was refused, with what of the dialogue is part
 * of the reason: the stage, the server's codes, the recipient's place in the envelope, and the
 * lengths that did not fit. Never the server's words, which may repeat what the client said.
 */
final class MailError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What went wrong. */
        public readonly Kind $kind,
        /** Where in the dialogue it went wrong, where it was in one. */
        public readonly ?Stage $stage = null,
        /** The server's three-digit code, where its reply is the reason. */
        public readonly ?int $serverCode = null,
        /** The server's enhanced status code (RFC 3463), such as `5.7.8`, where its reply gave one. */
        #[SensitiveParameter]
        public readonly ?string $enhanced = null,
        /** The place of the recipient the server refused, in the envelope's order from 0, never its address. */
        public readonly ?int $recipient = null,
        /**
         * How many bytes the message is, and how many it may be, where its size is the reason.
         *
         * @var ?array{int, int}
         */
        #[SensitiveParameter]
        public readonly ?array $sizes = null,
    ) {
        parent::__construct(self::sentence($kind, $stage, $serverCode, $enhanced, $recipient, $sizes));
    }

    /** @internal An error of {@see Kind::TooLarge}: `bytes` where `most` may be. */
    public static function tooLarge(int $bytes, int $most): self
    {
        return new self(Kind::TooLarge, sizes: [$bytes, $most]);
    }

    /** What went wrong, in `snake_case`, the same in every language. */
    public function kind(): string
    {
        return $this->kind->value;
    }

    /** Whether the same may pass if it is tried again later: the server answered with a transient failure. */
    public function transient(): bool
    {
        return $this->kind === Kind::Transient;
    }

    /** @internal The same error, the server having answered `code` and `enhanced`. */
    public function answered(int $code, #[SensitiveParameter] ?string $enhanced): self
    {
        return new self($this->kind, $this->stage, $code, $enhanced, $this->recipient, $this->sizes);
    }

    /** @internal The same error, about the recipient at `index` of the envelope. */
    public function recipientAt(int $index): self
    {
        return new self($this->kind, $this->stage, $this->serverCode, $this->enhanced, $index, $this->sizes);
    }

    /**
     * The reason, then the stage, the recipient's place, the server's codes and the sizes, where
     * there are any.
     *
     * @param ?array{int, int} $sizes
     */
    private static function sentence(
        Kind $kind,
        ?Stage $stage,
        ?int $code,
        #[SensitiveParameter]
        ?string $enhanced,
        ?int $recipient,
        #[SensitiveParameter]
        ?array $sizes,
    ): string {
        $sentence = $kind->sentence();
        if ($stage !== null) {
            $sentence .= " {$stage->said()}";
        }
        if ($recipient !== null) {
            $sentence .= ", for the envelope's recipient {$recipient} counted from 0, so the message went to no one";
        }
        if ($code !== null) {
            $sentence .= $enhanced === null ? " ({$code})" : " ({$code} {$enhanced})";
        }
        if ($sizes !== null) {
            $sentence .= ": it is {$sizes[0]} bytes, and may be {$sizes[1]}";
        }

        return $sentence;
    }
}
