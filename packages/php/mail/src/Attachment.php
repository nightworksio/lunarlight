<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;

/**
 * A file a message carries, written as a part of its own after the text (RFC 2183): its media
 * type, its name, and its bytes in base64.
 *
 * Its name and its type are checked when it is made, so no name or type ends a line, closes a
 * parameter or names a boundary: no attachment adds a field or a part. Dumping it shows its name,
 * its type and its length, never its bytes, which may be large.
 */
final readonly class Attachment
{
    /** The most bytes of an attachment's name: what a file's name holds on the file systems a reader saves it to. */
    public const int MOST_FILENAME = 255;

    /** The most bytes of a media type: a type and a subtype of at most 127 characters each and the slash between them (RFC 6838 §4.2). */
    public const int MOST_MEDIA_TYPE = 255;

    /** The most attachments one message carries. */
    public const int MOST = 100;

    /** The most characters of a line of base64 (RFC 2045 §6.8). */
    public const int MOST_BASE64_LINE = 76;

    /**
     * The boundary between a message's text and its attachments (RFC 2046 §5.1.3). It holds `=_`,
     * which neither base64 nor the quoted-printable encoding holds, and is no beginning of
     * {@see Message::BOUNDARY} nor it of this, so no part holds either boundary.
     */
    public const string MIXED_BOUNDARY = '=_mixed';

    /** What starts a name in RFC 2231's extended form: its charset and an empty language. */
    private const string EXTENDED = "UTF-8''";

    private function __construct(
        /** The name it is saved by. */
        public string $filename,
        /** Its media type, in lower case. */
        public string $mediaType,
        /** Its bytes. */
        public string $content,
    ) {}

    /**
     * `content`, named `filename`, of the media type `mediaType`, such as `application/pdf`,
     * which is written in lower case.
     *
     * @throws MailError {@see Kind::BadFilename} where `filename` is empty, `.` or `..`, longer
     *                   than {@see self::MOST_FILENAME} bytes, or holds a control character, a line separator, a
     *                   quote, a slash, a backslash or a character that hides or reorders text;
     *                   {@see Kind::BadMediaType} where `mediaType` is not a type and a subtype of letters,
     *                   digits and `!#$&-^_.+`, each started by a letter or a digit, or is a `multipart` or
     *                   `message` type, which a part in base64 is not (RFC 2045 §6.4)
     */
    public static function of(string $filename, string $mediaType, string $content): self
    {
        $filename = Characters::text($filename);
        if (!self::named($filename)) {
            throw new MailError(Kind::BadFilename);
        }
        $typed = '~^[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}/[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}$~D';
        if (preg_match($typed, $mediaType) !== 1 || preg_match('~^(multipart|message)/~i', $mediaType) === 1) {
            throw new MailError(Kind::BadMediaType);
        }

        return new self($filename, strtolower($mediaType), $content);
    }

    /**
     * The part it is written as: its `Content-Type` naming it as RFC 2047 writes a name, for the
     * readers that read a name nowhere else, its `Content-Disposition` naming it as RFC 2231
     * writes one, its `Content-Transfer-Encoding`, a blank line, and its bytes in base64 in lines
     * of {@see self::MOST_BASE64_LINE} characters, each ended by CRLF.
     */
    public function part(): string
    {
        return $this->fields() . self::base64($this->content);
    }

    /** @internal The part's length in bytes, worked out before its base64 is. */
    public function length(): int
    {
        $characters = intdiv(\strlen($this->content) + 2, 3) * 4;
        $lines = intdiv($characters + self::MOST_BASE64_LINE - 1, self::MOST_BASE64_LINE);

        return \strlen($this->fields()) + $characters + 2 * $lines;
    }

    /** @return array{filename: string, mediaType: string, length: int} */
    public function __debugInfo(): array
    {
        return ['filename' => $this->filename, 'mediaType' => $this->mediaType, 'length' => \strlen($this->content)];
    }

    /** The part's fields and the blank line after them. */
    private function fields(): string
    {
        $head = new Head();
        $head->start('Content-Type');
        $head->token("{$this->mediaType};");
        $quoted = "name=\"{$this->filename}\"";
        if (Characters::plain($this->filename) && \strlen($quoted) < Head::MOST_HEADER_LINE) {
            $head->token($quoted);
        } else {
            // RFC 2047 §5 keeps encoded-words out of a quoted string, and the readers that name
            // a file by this parameter alone decode them there all the same.
            $head->encoded($this->filename, 'name="', '"');
        }
        $head->end();
        $head->start('Content-Disposition');
        $head->token('attachment;');
        $quoted = "filename=\"{$this->filename}\"";
        if (Characters::plain($this->filename) && \strlen($quoted) < Head::MOST_HEADER_LINE) {
            $head->token($quoted);
        } else {
            foreach (self::extended($this->filename) as $segment) {
                $head->token($segment);
            }
        }
        $head->end();
        $head->start('Content-Transfer-Encoding');
        $head->token('base64');
        $head->end();

        return $head->text() . "\r\n";
    }

    /**
     * Whether `filename` is the name of a file a reader saves: not empty, `.` or `..`, at most
     * {@see self::MOST_FILENAME} bytes, and no character that ends a line, closes a quoted
     * string, names a directory, or hides or reorders text.
     */
    private static function named(string $filename): bool
    {
        if ($filename === '' || $filename === '.' || $filename === '..' || \strlen($filename) > self::MOST_FILENAME) {
            return false;
        }
        if (Characters::control($filename) || preg_match('~[\x{2028}\x{2029}"/\\\\]~u', $filename) === 1) {
            return false;
        }
        foreach (Characters::of($filename) as $character) {
            if (Characters::hides($character)) {
                return false;
            }
        }

        return true;
    }

    /**
     * `filename` as the `filename*` parameter of RFC 2231 §3 and §4: its bytes in UTF-8, each but
     * an `attr-char` of RFC 5987 written `%XX`, in one segment where it fits a line and in
     * numbered ones where it does not, each holding whole characters and all but the last ended
     * by `;`.
     *
     * @return list<string>
     */
    private static function extended(string $filename): array
    {
        $encoded = array_map(self::percentEncoded(...), Characters::of($filename));
        $whole = 'filename*=' . self::EXTENDED . implode('', $encoded);
        if (\strlen($whole) < Head::MOST_HEADER_LINE) {
            return [$whole];
        }
        $segments = [];
        $segment = 'filename*0*=' . self::EXTENDED;
        foreach ($encoded as $character) {
            // A segment, its `;` and the space before it fill at most a line.
            if (\strlen($segment) + \strlen($character) + 2 > Head::MOST_HEADER_LINE) {
                $segments[] = "{$segment};";
                $segment = 'filename*' . \count($segments) . '*=';
            }
            $segment .= $character;
        }
        $segments[] = $segment;

        return $segments;
    }

    /** `character` in UTF-8, each byte but an `attr-char` written `%XX`. */
    private static function percentEncoded(string $character): string
    {
        $written = '';
        foreach (str_split($character) as $byte) {
            $written .= preg_match('/^[A-Za-z0-9!#$&+.^_`|~-]$/D', $byte) === 1 ? $byte : \sprintf('%%%02X', \ord($byte));
        }

        return $written;
    }

    /** `bytes` in base64 (RFC 2045 §6.8), in lines of {@see self::MOST_BASE64_LINE} characters, each ended by CRLF. */
    private static function base64(string $bytes): string
    {
        $written = '';
        foreach (str_split($bytes, 57) as $line) {
            if ($line !== '') {
                $written .= base64_encode($line) . "\r\n";
            }
        }

        return $written;
    }
}
