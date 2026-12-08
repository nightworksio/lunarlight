<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Mail\Internal\Characters;
use SensitiveParameter;
use Stringable;

/** A message's id (RFC 5322 §3.6.4), written between angle brackets. */
final readonly class MessageId implements Stringable
{
    /** The most bytes of a message id between its angle brackets: what a line holds with its field's name. */
    public const int MOST = 960;

    private function __construct(
        /** The id as written inside its angle brackets. */
        #[SensitiveParameter]
        public string $id,
    ) {}

    /**
     * The id `left@domain`: `left` a dot-atom of ASCII and `domain` a host name, so the id is the
     * `dot-atom-text` form every reader takes.
     *
     * Which `left` is unique is the caller's: a random value, or a key of what the message is
     * about, at a domain the sender owns.
     *
     * @throws MailError {@see Kind::BadMessageId} where it is not such an id, or is longer than
     *                   {@see self::MOST} bytes
     */
    public static function of(#[SensitiveParameter] string $left, #[SensitiveParameter] string $domain): self
    {
        return new self(self::identity($left, $domain) ?? throw new MailError(Kind::BadMessageId));
    }

    /**
     * The id `text` writes, with its angle brackets or without them.
     *
     * @throws MailError as {@see self::of()}
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        return new self(self::identified($text) ?? throw new MailError(Kind::BadMessageId));
    }

    /**
     * @internal The id `text` writes, with its angle brackets or without them, where it is one
     *           {@see self::of()} takes: a message id and a content id alike.
     */
    public static function identified(#[SensitiveParameter] string $text): ?string
    {
        $inside = str_starts_with($text, '<') && str_ends_with($text, '>')
            ? substr($text, 1, -1)
            : $text;
        $at = strrpos($inside, '@');

        return $at === false ? null : self::identity(substr($inside, 0, $at), substr($inside, $at + 1));
    }

    /**
     * The id `left@domain`, where `left` is a dot-atom of ASCII, `domain` a host name, and the two
     * at most {@see self::MOST} bytes.
     */
    private static function identity(#[SensitiveParameter] string $left, #[SensitiveParameter] string $domain): ?string
    {
        $left = Characters::text($left);
        $domain = Characters::text($domain);
        $id = "{$left}@{$domain}";

        return Characters::dotAtom($left, false) && Characters::hostName($domain) && \strlen($id) <= self::MOST
            ? $id
            : null;
    }

    public function __toString(): string
    {
        return "<{$this->id}>";
    }
}
