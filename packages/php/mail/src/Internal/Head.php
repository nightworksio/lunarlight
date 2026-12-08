<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Internal;

use Lunarlight\Mail\Mailbox;
use SensitiveParameter;

/**
 * A message's header block, each field written whole: tokens joined by single spaces, a line
 * folded before a token that would make it longer than RFC 5322 and RFC 2047 allow, and text
 * that is not plain ASCII written as RFC 2047 encoded-words.
 *
 * @internal
 */
final class Head
{
    /** The most characters of a header line where the writer chooses where lines end (RFC 5322 §2.1.1). */
    public const int MOST_HEADER_LINE = 78;

    /** The most characters of a header line holding an encoded-word (RFC 2047 §2). */
    public const int MOST_ENCODED_LINE = 76;

    /** The most characters of one encoded-word (RFC 2047 §2). */
    public const int MOST_ENCODED_WORD = 75;

    /** The most bytes of a field's name: the name and its colon fill at most one line. */
    public const int MOST_FIELD_NAME = 77;

    private const string OPEN = '=?UTF-8?Q?';

    private const string CLOSE = '?=';

    /** What a Q-encoded word in a phrase holds as itself: letters, digits and `!*+-/` (RFC 2047 §5(3)). */
    private const string Q_LITERAL = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!*+-/';

    /**
     * The most characters an encoded-word of one character takes after its space: its space,
     * its delimiters, and four bytes of UTF-8, each written `=XX`.
     */
    private const int WIDEST = 1 + 10 + 12 + 2;

    private string $text = '';

    private int $width = 0;

    private bool $encoded = false;

    /**
     * `name`, where it is a field's name: printable ASCII but the colon (RFC 5322 §2.2), of at most
     * {@see self::MOST_FIELD_NAME} bytes.
     */
    public static function named(string $name): bool
    {
        return preg_match('/^[\x21-\x39\x3B-\x7E]{1,77}$/D', $name) === 1;
    }

    /** Starts the field `name`, written until {@see self::end()}. */
    public function start(string $name): void
    {
        $this->text .= "{$name}:";
        $this->width = \strlen($name) + 1;
        $this->encoded = false;
    }

    /** Ends the field. */
    public function end(): void
    {
        $this->text .= "\r\n";
    }

    /** The field `name` listing `mailboxes`, where there are any. */
    public function listed(string $name, Mailbox ...$mailboxes): void
    {
        if ($mailboxes === []) {
            return;
        }
        $this->start($name);
        $last = array_key_last($mailboxes);
        foreach ($mailboxes as $at => $mailbox) {
            $this->mailbox($mailbox, $at === $last);
        }
        $this->end();
    }

    /** The header block written. */
    public function text(): string
    {
        return $this->text;
    }

    /** `token` whole, after a space or a fold. */
    public function token(#[SensitiveParameter] string $token): void
    {
        $most = $this->encoded ? self::MOST_ENCODED_LINE : self::MOST_HEADER_LINE;
        if ($this->width + 1 + \strlen($token) > $most) {
            $this->fold();
        }
        $this->text .= " {$token}";
        $this->width += 1 + \strlen($token);
    }

    /**
     * `text`, which is UTF-8, as encoded-words, `before` written ahead of the first of them and
     * `after` behind the last, each word sized so that the line it stands on holds it with both.
     */
    public function encoded(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        string $before = '',
        #[SensitiveParameter]
        string $after = '',
    ): void {
        $characters = Characters::of($text);
        $ahead = $before;
        $at = 0;
        $count = \count($characters);
        while ($at < $count) {
            $beside = \strlen($ahead) + \strlen($after);
            if ($this->width + self::WIDEST + $beside > self::MOST_ENCODED_LINE) {
                $this->fold();
            }
            $room = min(self::MOST_ENCODED_WORD, self::MOST_ENCODED_LINE - $this->width - 1 - $beside);
            $word = self::OPEN . self::qEncoded($characters[$at]);
            $at++;
            while ($at < $count) {
                $written = self::qEncoded($characters[$at]);
                if (\strlen($word) + \strlen($written) + \strlen(self::CLOSE) > $room) {
                    break;
                }
                $word .= $written;
                $at++;
            }
            $word = $ahead . $word . self::CLOSE . ($at === $count ? $after : '');
            $ahead = '';
            $this->encoded = true;
            $this->token($word);
        }
    }

    /**
     * `text` as unstructured text (RFC 5322 §3.2.5): its words as they are where it is printable
     * ASCII that reads as nothing but itself and fits the lines, else as encoded-words.
     */
    public function unstructured(#[SensitiveParameter] string $text): void
    {
        $words = explode(' ', $text);
        $fits = true;
        foreach ($words as $word) {
            $fits = $fits && $word !== '' && \strlen($word) < self::MOST_HEADER_LINE;
        }
        if (Characters::plain($text) && $fits) {
            foreach ($words as $word) {
                $this->token($word);
            }
        } else {
            $this->encoded($text);
        }
    }

    /**
     * `mailbox` as a name-addr (RFC 5322 §3.4), its display name where it has one and its address
     * always between angle brackets, so no reader takes an address for an encoded-word.
     */
    public function mailbox(Mailbox $mailbox, bool $last): void
    {
        if ($mailbox->name !== null) {
            $this->phrase($mailbox->name);
        }
        $this->token("<{$mailbox->address}>" . ($last ? '' : ','));
    }

    /**
     * `name` as a phrase: a quoted string where it is printable ASCII that reads as nothing but
     * itself and fits a line, else encoded-words (RFC 2047 §5(3)). A name holds no quote or
     * backslash, so the quoted string needs no escape.
     */
    private function phrase(string $name): void
    {
        $quoted = "\"{$name}\"";
        if (Characters::plain($name) && \strlen($quoted) < self::MOST_HEADER_LINE) {
            $this->token($quoted);
        } else {
            $this->encoded($name);
        }
    }

    private function fold(): void
    {
        $this->text .= "\r\n";
        $this->width = 0;
        $this->encoded = false;
    }

    /**
     * `character` as Q-encoded text (RFC 2047 §4.2): letters, digits and `!*+-/` as themselves,
     * which RFC 2047 §5(3) allows in a phrase, a space as `_`, and every other byte as `=XX`.
     */
    private static function qEncoded(#[SensitiveParameter] string $character): string
    {
        // A character beyond ASCII is not in the list, which holds ASCII alone, so each of its
        // bytes is written `=XX`.
        return match (true) {
            $character === ' ' => '_',
            str_contains(self::Q_LITERAL, $character) => $character,
            default => '=' . implode('=', str_split(strtoupper(bin2hex($character)), 2)),
        };
    }
}
