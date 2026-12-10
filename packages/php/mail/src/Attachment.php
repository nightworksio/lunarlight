<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Bytes\Lists;
use Lunarlight\Http\Percent;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A file a message carries, written as a part of its own (RFC 2183): its media type, its name, and
 * its bytes in base64.
 *
 * An attachment is a part after the text that a reader offers to save. An inline part
 * ({@see self::inline()}) is one the HTML shows by its content id, as `<img src="cid:…">`
 * (RFC 2392), and stands beside the HTML in a `multipart/related` part (RFC 2387).
 *
 * Its name, its type and its content id are checked when it is made, so none of them ends a line,
 * closes a parameter or names a boundary: no attachment adds a field or a part. Dumping it shows
 * its name, its type, its content id and its length, never its bytes, which may be large and may be
 * private: they are held in a `SensitiveParameterValue`, so neither `var_export`, a cast to an
 * array nor `json_encode` reads them, and an attachment is not serialised.
 */
final readonly class Attachment
{
    /** The most bytes of an attachment's name: what a file's name holds on the file systems a reader saves it to. */
    public const int MOST_FILENAME = 255;

    /**
     * The most bytes of a media type: a type and a subtype of at most 127 characters each and the
     * slash between them (RFC 6838 §4.2).
     */
    public const int MOST_MEDIA_TYPE = 255;

    /** The most attachments one message carries, its inline parts among them. */
    public const int MOST = 100;

    /** The most characters of a line of base64 (RFC 2045 §6.8). */
    public const int MOST_BASE64_LINE = 76;

    /**
     * The boundary between a message's text and its attachments (RFC 2046 §5.1.3). It holds `=_`,
     * which neither base64 nor the quoted-printable encoding holds, and no boundary of a message
     * is the beginning of another ({@see Message::BOUNDARY}, {@see self::RELATED_BOUNDARY} and
     * this), so no part holds any of them.
     */
    public const string MIXED_BOUNDARY = '=_mixed';

    /**
     * The boundary between a message's HTML and the inline parts it shows (RFC 2387 §3), held to
     * the same rules as {@see self::MIXED_BOUNDARY}.
     */
    public const string RELATED_BOUNDARY = '=_related';

    /** What starts a name in RFC 2231's extended form: its charset and an empty language. */
    private const string EXTENDED = "UTF-8''";

    /** The bytes one line of base64 writes: each four characters write three. */
    private const int LINE_BYTES = self::MOST_BASE64_LINE / 4 * 3;

    /**
     * What RFC 5987 writes as itself in an extended name (`attr-char`) besides RFC 3986's unreserved
     * characters.
     */
    private const string ATTR_CHAR = '!#$&+^`|';

    /**
     * The characters a `cid:` URL holds as themselves besides RFC 3986's unreserved ones: the `@`.
     * Every other byte of a content id is written `%XX` (RFC 2392 §2), so no URL is cut short by a
     * `#` or a `?`, and none closes the HTML attribute it stands in.
     */
    private const string URL_CHARACTERS = '@';

    /** Its bytes, out of every dump's reach. */
    private SensitiveParameterValue $content;

    private function __construct(
        /** The name it is saved by. */
        #[SensitiveParameter]
        public string $filename,
        /** Its media type, in lower case. */
        #[SensitiveParameter]
        public string $mediaType,
        #[SensitiveParameter]
        string $content,
        /** Its content id, without its angle brackets, where it is an inline part. */
        #[SensitiveParameter]
        public ?string $contentId = null,
    ) {
        $this->content = new SensitiveParameterValue($content);
    }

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
    public static function of(
        #[SensitiveParameter]
        string $filename,
        #[SensitiveParameter]
        string $mediaType,
        #[SensitiveParameter]
        string $content,
    ): self {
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
     * The same file as an inline part the HTML shows by `contentId`, such as `logo@example.org`,
     * with its angle brackets or without them: written `Content-Disposition: inline` with a
     * `Content-ID`, and shown where the HTML names {@see self::url()}.
     *
     * A content id is a message id (RFC 2045 §7, RFC 5322 §3.6.4), held to the form
     * {@see MessageId::of()} takes: a dot-atom of ASCII, `@`, and a host name. One of letters,
     * digits, dots and hyphens alone is written in its URL as it is, which every reader matches.
     *
     * @throws MailError {@see Kind::BadContentId} where `contentId` is not such an id, or is longer
     *                   than {@see MessageId::MOST} bytes
     */
    public function inline(#[SensitiveParameter] string $contentId): self
    {
        $id = MessageId::identified($contentId);
        if ($id === null) {
            throw new MailError(Kind::BadContentId);
        }

        return new self($this->filename, $this->mediaType, $this->content(), $id);
    }

    /** Its bytes. */
    public function content(): string
    {
        /** @var string */
        return $this->content->getValue();
    }

    /**
     * The `cid:` URL the HTML shows it by (RFC 2392), such as `cid:logo@example.org`, where it is an
     * inline part: its content id, each byte but a letter, a digit, `-._~` and `@` written `%XX`.
     */
    public function url(): ?string
    {
        if ($this->contentId === null) {
            return null;
        }
        return 'cid:' . Percent::encode($this->contentId, self::URL_CHARACTERS);
    }

    /**
     * The part it is written as: its `Content-Type` naming it as RFC 2047 writes a name, for the
     * readers that read a name nowhere else, its `Content-Disposition` (`attachment`, or `inline`
     * for an inline part) naming it as RFC 2231 writes one, an inline part's `Content-ID`, its
     * `Content-Transfer-Encoding`, a blank line, and its bytes in base64 in lines of
     * {@see self::MOST_BASE64_LINE} characters, each ended by CRLF.
     */
    public function part(): string
    {
        return $this->fields() . self::base64($this->content());
    }

    /** @internal The part's length in bytes, worked out before its base64 is. */
    public function length(): int
    {
        $characters = intdiv(\strlen($this->content()) + 2, 3) * 4;
        $lines = intdiv(\strlen($this->content()) + self::LINE_BYTES - 1, self::LINE_BYTES);

        return \strlen($this->fields()) + $characters + 2 * $lines;
    }

    /** @return array{filename: string, mediaType: string, contentId: ?string, length: int} */
    public function __debugInfo(): array
    {
        return [
            'filename' => $this->filename,
            'mediaType' => $this->mediaType,
            'contentId' => $this->contentId,
            'length' => \strlen($this->content()),
        ];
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
        $head->token($this->contentId === null ? 'attachment;' : 'inline;');
        $quoted = "filename=\"{$this->filename}\"";
        if (Characters::plain($this->filename) && \strlen($quoted) < Head::MOST_HEADER_LINE) {
            $head->token($quoted);
        } else {
            foreach (self::extended($this->filename) as $segment) {
                $head->token($segment);
            }
        }
        $head->end();
        if ($this->contentId !== null) {
            // An id of at most `MessageId::MOST` bytes fills one line after its field's name, so it
            // is never folded.
            $head->start('Content-ID');
            $head->token("<{$this->contentId}>");
            $head->end();
        }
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
    private static function named(#[SensitiveParameter] string $filename): bool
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
    private static function extended(#[SensitiveParameter] string $filename): array
    {
        $encoded = Lists::map(self::percentEncoded(...), Characters::of($filename));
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
    private static function percentEncoded(#[SensitiveParameter] string $character): string
    {
        return Percent::encode($character, self::ATTR_CHAR);
    }

    /** `bytes` in base64 (RFC 2045 §6.8), in lines of {@see self::MOST_BASE64_LINE} characters, each ended by CRLF. */
    private static function base64(#[SensitiveParameter] string $bytes): string
    {
        $written = '';
        foreach (str_split($bytes, self::LINE_BYTES) as $line) {
            if ($line !== '') {
                $written .= base64_encode($line) . "\r\n";
            }
        }

        return $written;
    }
}
