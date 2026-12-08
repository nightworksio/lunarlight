<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * The bytes a server sent, read into replies as they complete (RFC 5321 §4.2).
 *
 * Each reply is at most {@see self::MOST_REPLY} bytes, every line's code, separator and line end
 * counted, in at most {@see self::MOST_LINES} lines of at most {@see self::MOST_LINE} bytes, so a
 * server that never ends a line or a reply is refused before it fills the memory.
 */
final class Replies
{
    /** The most bytes one reply may hold, every line's code, separator and line end counted. */
    public const int MOST_REPLY = 16_384;

    /**
     * The most bytes one line of a reply may hold, its line end aside. RFC 5321 §4.5.3.1.5 bounds
     * a reply line at 512 bytes; servers write longer, and a reader that refused them would refuse
     * servers that work.
     */
    public const int MOST_LINE = 2_048;

    /** The most lines one reply may hold. */
    public const int MOST_LINES = 128;

    private string $buffered = '';

    /** @var list<string> */
    private array $lines = [];

    private int $bytes = 0;

    private ?int $code = null;

    /** Takes `bytes`, the next the server sent. */
    public function take(#[SensitiveParameter] string $bytes): void
    {
        $this->buffered .= $bytes;
    }

    /** Whether it holds bytes of no whole reply yet: what the server sent beyond the replies read. */
    public function pending(): bool
    {
        return $this->buffered !== '' || $this->lines !== [];
    }

    /**
     * The next whole reply, where the bytes taken complete one.
     *
     * @throws MailError {@see Kind::UnreadableReply} where a line holds no code from 200 to 599,
     *                   or another code than the line before it in its reply, and {@see Kind::ReplyTooLong} where
     *                   a line or a reply is longer than is read. After an error the bytes are no replies, and
     *                   nothing more is read from them.
     */
    public function reply(): ?Reply
    {
        while (($end = strpos($this->buffered, "\r\n")) !== false) {
            if ($end > self::MOST_LINE) {
                throw new MailError(Kind::ReplyTooLong);
            }
            $line = Utf8::lossy(substr($this->buffered, 0, $end));
            $this->buffered = substr($this->buffered, $end + 2);
            // A code from 200 to 599, then a space, a hyphen before a line that follows, or nothing.
            if (preg_match('/^[2-5][0-9]{2}(?=[ -]|$)/D', $line, $parsed) !== 1) {
                throw new MailError(Kind::UnreadableReply);
            }
            $code = (int) $parsed[0];
            if ($this->code !== null && $this->code !== $code) {
                throw new MailError(Kind::UnreadableReply);
            }
            $this->code = $code;
            $this->bytes += $end + 2;
            $this->lines[] = substr($line, 4);
            if ($this->bytes > self::MOST_REPLY || \count($this->lines) > self::MOST_LINES) {
                throw new MailError(Kind::ReplyTooLong);
            }
            if (substr($line, 3, 1) !== '-') {
                $this->code = null;
                $this->bytes = 0;
                $lines = $this->lines;
                $this->lines = [];

                return new Reply($code, self::enhanced($lines[0]), $lines);
            }
        }
        if (\strlen($this->buffered) > self::MOST_LINE) {
            throw new MailError(Kind::ReplyTooLong);
        }

        return null;
    }

    /**
     * The enhanced status code `text` starts with, where it starts with one: a class of 2, 4 or
     * 5, a subject and a detail of at most three digits each (RFC 3463 §2).
     */
    private static function enhanced(#[SensitiveParameter] string $text): ?string
    {
        $code = explode(' ', $text)[0];

        return preg_match('/^[245]\.[0-9]{1,3}\.[0-9]{1,3}$/D', $code) === 1 ? $code : null;
    }
}
