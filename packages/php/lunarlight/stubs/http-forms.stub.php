<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: a form's fields and the limits it is read within. The stubs of
// `http` are a file for each part of it, `http-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter; what may hold a credential is behind a method,
// and hands it over as a `Secret` or a `SecretText`. It is never loaded: the extension defines
// these classes. The extension's `tests/StubTest.php` holds each class, property and method here to
// the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Secret;
    use SensitiveParameter;
    use ValueError;

    /**
     * How much of a form is read: its bytes as written, and its fields. Each is checked before the
     * work it bounds.
     */
    final class FormLimits
    {
        /** The most bytes of a form that are read, as it is written. */
        public readonly int $mostBytes;

        /** The most fields of a form that are read. */
        public readonly int $mostFields;

        /**
         * At most `most_bytes` bytes and `most_fields` fields, each the reader's own where it is
         * left out: a mebibyte and a thousand.
         *
         * @throws ValueError where either is below zero
         */
        public function __construct(?int $most_bytes = null, ?int $most_fields = null)
        {
        }
    }

    /**
     * The fields of a form, each a name and a value held as a `Secret`, in the order they were
     * written. Only the extension makes one.
     */
    final class Form
    {
        /**
         * The first name, in the order written, that more than one field is named, or `null`: for a
         * caller that refuses a form any field of which is given twice.
         */
        public readonly ?string $repeated;

        private function __construct()
        {
        }

        /**
         * The fields `written` holds, a form's body or a query, within `limits`, the reader's own
         * where they are left out. A byte sequence that is no UTF-8 is read as U+FFFD.
         *
         * @throws FormError of `too_long` or `too_many`
         */
        public static function read(
            #[SensitiveParameter]
            string $written,
            ?FormLimits $limits = null,
        ): Form {
        }

        /**
         * Each field, its name and its value, in the order written.
         *
         * @return list<array{string, Secret}>
         */
        public function fields(): array
        {
        }

        /**
         * Every value of a field named `name`, in order.
         *
         * @return list<Secret>
         */
        public function all(string $name): array
        {
        }

        /**
         * The value of the field named `name`, or `null` where none is.
         *
         * @throws FormError of `repeated` where more than one field is named `name`: which is meant
         *                   cannot be told
         */
        public function get(string $name): ?Secret
        {
        }

        /**
         * What a dump shows of it: the names of its fields, in order.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a form is not read, or a value not given. */
    enum FormKind: string
    {
        /** It is longer than is read. */
        case TooLong = 'too_long';

        /** It has more fields than are read. */
        case TooMany = 'too_many';

        /** The one value of a name was asked for, and more than one field has it. */
        case Repeated = 'repeated';
    }

    /**
     * A form that is not read, or one value of a name that more than one field has: why, and
     * nothing of the form.
     */
    final class FormError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly FormKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): FormKind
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
