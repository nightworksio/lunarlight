<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Text;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use SensitiveParameter;

/** The parts of a message written alone, and a message as `DATA` carries it. */
final class Mail
{
    /** The most characters of a quoted-printable line, its soft line break's `=` among them (RFC 2045 §6.7, rule 5). */
    public const int MOST_QUOTED_LINE = 76;

    /** The most bytes of a line of a message, its CRLF aside (RFC 5322 §2.1.1, RFC 5321 §4.5.3.1.6). */
    public const int MOST_LINE = 998;

    /**
     * The field `name` holding `text` as unstructured text (RFC 5322 §3.2.5), ended by its CRLF:
     * its words as they are where it is printable ASCII that reads as nothing but itself and fits
     * the lines, else as encoded-words. A `Subject` is written so.
     *
     * Every line break and control character in `text` is written encoded, so no text adds a
     * field; a caller that wants one line of a title makes it one with {@see self::oneLine()}
     * first.
     *
     * @throws MailError {@see Kind::BadFieldName} where `name` is not printable ASCII without a
     *                   colon, of at most 77 bytes
     */
    public static function unstructuredField(string $name, #[SensitiveParameter] string $text): string
    {
        if (!Head::named($name)) {
            throw new MailError(Kind::BadFieldName);
        }
        $head = new Head();
        $head->start($name);
        $head->unstructured(Characters::text($text));
        $head->end();

        return $head->text();
    }

    /**
     * The field `name` listing `mailboxes`, ended by its CRLF: each a name-addr (RFC 5322 §3.4),
     * joined by commas and folded after them. A `To`, a `Cc` or a `Reply-To` is written so.
     *
     * @param list<Mailbox> $mailboxes
     *
     * @throws MailError {@see Kind::BadFieldName} as {@see self::unstructuredField()} says, and
     *                   {@see Kind::NoRecipient} where `mailboxes` is empty, as a field lists at least one
     */
    public static function addressField(string $name, #[SensitiveParameter] array $mailboxes): string
    {
        if (!Head::named($name)) {
            throw new MailError(Kind::BadFieldName);
        }
        if ($mailboxes === []) {
            throw new MailError(Kind::NoRecipient);
        }
        $head = new Head();
        $head->listed($name, ...$mailboxes);

        return $head->text();
    }

    /**
     * `text` in the quoted-printable encoding (RFC 2045 §6.7): each of its lines, ended by CR LF,
     * LF or CR, written as a line ended by CRLF; every byte but printable ASCII other than `=`,
     * and a space or tab that does not end its line, written `=XX`; a line longer than
     * {@see self::MOST_QUOTED_LINE} broken by soft line breaks.
     *
     * The encoding holds no `=` that is not followed by two hexadecimal digits or a line break,
     * so it never holds `=_`, which a message's boundary begins with, and no body holds the
     * boundary.
     */
    public static function quotedPrintable(#[SensitiveParameter] string $text): string
    {
        $text = Characters::text($text);
        $written = '';
        foreach (self::lines($text) as $line) {
            $width = 0;
            $length = \strlen($line);
            for ($at = 0; $at < $length; $at++) {
                $last = $at === $length - 1;
                $byte = $line[$at];
                $literal = match ($byte) {
                    '=' => false,
                    ' ', "\t" => !$last,
                    default => \ord($byte) >= 0x21 && \ord($byte) <= 0x7E,
                };
                $encoded = $literal ? $byte : \sprintf('=%02X', \ord($byte));
                $room = $last ? self::MOST_QUOTED_LINE : self::MOST_QUOTED_LINE - 1;
                if ($width + \strlen($encoded) > $room) {
                    $written .= "=\r\n";
                    $width = 0;
                }
                $written .= $encoded;
                $width += \strlen($encoded);
            }
            $written .= "\r\n";
        }

        return $written;
    }

    /**
     * `at` as RFC 5322 §3.3 writes a date, in UTC as `+0000`, such as
     * `Fri, 21 Nov 1997 15:55:06 +0000`.
     */
    public static function date(DateTimeInterface $at): string
    {
        $utc = DateTimeImmutable::createFromInterface($at)->setTimezone(new DateTimeZone('UTC'));

        return $utc->format('D, d M Y H:i:s') . ' +0000';
    }

    /**
     * `text` as one line: every run of whitespace one space, every other control character removed,
     * no space at either end.
     */
    public static function oneLine(#[SensitiveParameter] string $text): string
    {
        $words = [];
        foreach (Text::words(Characters::text($text)) as $word) {
            $word = Pcre::replaced('/\p{Cc}/u', '', $word);
            if ($word !== '') {
                $words[] = $word;
            }
        }

        return implode(' ', $words);
    }

    /**
     * `message` as `DATA` carries it: each line that starts with a dot written with one more,
     * the last line ended, and the line `.` after it (RFC 5321 §4.5.2).
     *
     * @throws MailError {@see Kind::BareLineEnd} where `message` holds a CR or an LF that is not
     *                   part of a CRLF pair, which one server reads as a line's end and another does not, so that
     *                   a message could end early on one and smuggle another after it; and
     *                   {@see Kind::LineTooLong} where a line is longer than {@see self::MOST_LINE} bytes
     */
    public static function stuffed(#[SensitiveParameter] string $message): string
    {
        $message = Characters::text($message);
        $out = '';
        $lines = explode("\r\n", $message);
        // A message that ends its last line leaves an empty piece after it, which is no line.
        if (end($lines) === '') {
            array_pop($lines);
        }
        foreach ($lines as $line) {
            if (strpbrk($line, "\r\n") !== false) {
                throw new MailError(Kind::BareLineEnd);
            }
            if (\strlen($line) > self::MOST_LINE) {
                throw new MailError(Kind::LineTooLong);
            }
            $out .= (str_starts_with($line, '.') ? '.' : '') . $line . "\r\n";
        }

        return "{$out}.\r\n";
    }

    /**
     * The lines of `text`, each ended by CR LF, LF or CR or by the end of the text; a text ending
     * in a line break ends with the line it ends.
     *
     * @return list<string>
     */
    private static function lines(#[SensitiveParameter] string $text): array
    {
        $lines = explode("\n", Pcre::replaced('/\r\n?/', "\n", $text));
        if (\count($lines) > 1 && end($lines) === '') {
            array_pop($lines);
        }

        return $lines;
    }
}
