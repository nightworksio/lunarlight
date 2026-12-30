<?php

// The classes ext-lunarlight registers for a form posted in parts, under `Lunarlight\Http\`, as PHP
// declares them, for an analysis and for an editor: a body of `multipart/form-data` read within
// limits, between the lines of the boundary its `Content-Type` names. A plain value is a `readonly`
// property, which the extension serves by a getter; a part's content may be a password, so it is
// behind a method, and handed over as a `Secret`. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Secret;
    use SensitiveParameter;
    use ValueError;

    /**
     * How much of a body is read: its bytes, its parts, and of each part its headers, its content
     * and its name. Each is checked before the work it bounds.
     */
    final class MultipartLimits
    {
        /** The most bytes of a body that are read where none are given. */
        public const int MOST_BYTES = 33554432;

        /** The most parts that are read where none are given. */
        public const int MOST_PARTS = 1000;

        /** The most bytes of one part's headers that are read where none are given. */
        public const int MOST_HEADER_BYTES = 8192;

        /** The most bytes of one part's content that are read where none are given. */
        public const int MOST_PART_BYTES = 33554432;

        /** The most bytes of a part's name that are read where none are given. */
        public const int MOST_NAME_BYTES = 256;

        /** The most bytes of a body that are read. */
        public readonly int $mostBytes;

        /** The most parts that are read. */
        public readonly int $mostParts;

        /** The most bytes of one part's headers that are read. */
        public readonly int $mostHeaderBytes;

        /** The most bytes of one part's content that are read. */
        public readonly int $mostPartBytes;

        /** The most bytes of a part's name that are read. */
        public readonly int $mostNameBytes;

        /**
         * At most `most_bytes` bytes of a body and `most_parts` parts, and of one part
         * `most_header_bytes` bytes of headers, `most_part_bytes` bytes of content and
         * `most_name_bytes` bytes of its name, each the reader's own where it is left out.
         *
         * @throws ValueError where one is below zero
         */
        public function __construct(
            ?int $most_bytes = null,
            ?int $most_parts = null,
            ?int $most_header_bytes = null,
            ?int $most_part_bytes = null,
            ?int $most_name_bytes = null,
        ) {
        }
    }

    /**
     * The boundary a body's parts are told apart by, checked as RFC 2046, section 5.1.1 writes one.
     * Only the extension makes one.
     */
    final class Boundary
    {
        /** The most characters of a boundary. */
        public const int MOST_BYTES = 70;

        /** The boundary, as it was given. */
        public readonly string $text;

        private function __construct()
        {
        }

        /**
         * `text` as a boundary, or `null` where it is none: from one to seventy letters, digits,
         * spaces and `'()+_,-./:=?`, with no space at its end.
         */
        public static function read(string $text): ?Boundary
        {
        }

        /**
         * The boundary `content_type` names, a `Content-Type` read as a media type: `null` where it
         * is not `multipart/form-data`, cannot be read, or names no boundary or more than one.
         */
        public static function of(string $content_type): ?Boundary
        {
        }
    }

    /**
     * One part of a form: a field's value, or a file, its content held as a `Secret`. Only the
     * extension makes one.
     */
    final class FormPart
    {
        /** The field's name, as it was sent: text a stranger wrote. */
        public readonly string $name;

        /**
         * The file's name, as it was sent, or `null` where the part is no file: text a stranger
         * wrote, which may hold a path's separators, `..` or a control character, and names no place
         * to store it.
         */
        public readonly ?string $fileName;

        /**
         * The file's name where it can be one segment of a path, whole and as it is, or `null`:
         * where the part is no file, or its name is empty, holds a `/`, a `\` or a control
         * character, or is made of dots alone.
         */
        public readonly ?string $safeName;

        /**
         * What the part's one `Content-Type` says, as it is written, or `null` where it has none, or
         * more than one. It is the sender's word alone for what the content is.
         */
        public readonly ?string $contentType;

        /** The byte of the body the part starts at, after the line of its boundary. */
        public readonly int $at;

        private function __construct()
        {
        }

        /**
         * Each header, its name in lower case and its value without the space around it, in order.
         *
         * @return list<array{string, string}>
         */
        public function headers(): array
        {
        }

        /** The part's content, every byte between its headers and the line of the boundary after it. */
        public function content(): Secret
        {
        }

        /**
         * What a dump shows of it: its name, its file's name and how many bytes its content is.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The parts of a form posted as `multipart/form-data`, in the order they were written. Only the
     * extension makes one.
     */
    final class Multipart
    {
        /** The media type of a form posted in parts, without its boundary. */
        public const string MEDIA = 'multipart/form-data';

        /** The first name, in the order written, that more than one part is named, or `null`. */
        public readonly ?string $repeated;

        private function __construct()
        {
        }

        /**
         * The parts `body` holds between the lines of `boundary`, within `limits`, the reader's own
         * where they are left out.
         *
         * @throws MultipartError of the first fault from the start of the body, with the byte of
         *                        the body it is at and the part it is in
         */
        public static function read(
            #[SensitiveParameter]
            string $body,
            Boundary $boundary,
            ?MultipartLimits $limits = null,
        ): Multipart {
        }

        /**
         * Each part, in the order written.
         *
         * @return list<FormPart>
         */
        public function parts(): array
        {
        }

        /**
         * Every part named `name`, as it is written, in order.
         *
         * @return list<FormPart>
         */
        public function all(string $name): array
        {
        }

        /**
         * The part named `name`, or `null` where none is.
         *
         * @throws MultipartError of `repeated` where more than one part is named `name`, at the
         *                        second of them: which is meant cannot be told
         */
        public function get(string $name): ?FormPart
        {
        }

        /**
         * Whether `name` can be one segment of a path, whole and as it is: it is not empty, holds no
         * `/`, no `\` and no control character, and is not made of dots alone. Nothing is taken out
         * of a name to make it safe: one that is not is refused.
         */
        public static function isSafeName(string $name): bool
        {
        }

        /**
         * What a dump shows of it: the names of its parts, in order.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a body is not read as a form's parts, or a part not answered. */
    enum MultipartKind: string
    {
        /** The body is longer than is read. */
        case TooLong = 'too_long';

        /** No line of the body is its boundary. */
        case Unopened = 'unopened';

        /** A line of the boundary neither starts a part nor ends the body. */
        case Delimiter = 'delimiter';

        /** A line of the boundary follows the one that ends the body. */
        case AfterClose = 'after_close';

        /** The body holds more parts than are read. */
        case TooMany = 'too_many';

        /** A part's headers are longer than are read. */
        case HeaderTooLong = 'header_too_long';

        /** A line of a part's headers is no header. */
        case Header = 'header';

        /** A part has no one `Content-Disposition` of `form-data` that names it once. */
        case Disposition = 'disposition';

        /** A part's name is longer than is read. */
        case NameTooLong = 'name_too_long';

        /** A part's content is longer than is read. */
        case PartTooLong = 'part_too_long';

        /** The body ends before the boundary that ends its last part. */
        case Unclosed = 'unclosed';

        /** The one part of a name was asked for, and more than one part has it. */
        case Repeated = 'repeated';
    }

    /**
     * A body that is not read as a form's parts, or one part of a name that more than one part has:
     * why, the byte of the body the fault is at and the part it is in, and nothing of the body.
     */
    final class MultipartError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly MultipartKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        /** The part the fault is in, the first being 0, or `null` where it is in none. */
        public readonly ?int $part;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): MultipartKind
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }
}
