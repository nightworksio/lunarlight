<?php

// The classes ext-lunarlight registers for `statement`, as PHP declares them, for an analysis and
// for an editor: its classes under `Lunarlight\Native\Statement\`. A plain value is a `readonly`
// property, which the extension serves by a getter; what may hold a credential is behind a method.
// It is never loaded: the extension defines these classes. The extension's `tests/StubTest.php`
// holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Native\Statement {
    use Exception;
    use SensitiveParameter;
    use ValueError;

    final class Format
    {
        /** @return list<string> */
        public static function names(): array {}

        /** @throws ValueError */
        public static function named(string $name): string {}

        public static function detect(#[SensitiveParameter] string $bytes): ?string {}
    }

    final class Options
    {
        /**
         * @param array<array-key, mixed> $limits
         *
         * @throws ValueError
         */
        public function __construct(int $year, ?array $limits = null) {}
    }

    final class Reader
    {
        /**
         * @return list<Statement>
         *
         * @throws Unreadable|ValueError
         */
        public static function read(
            #[SensitiveParameter]
            string $bytes,
            Options $options,
            ?string $format = null,
        ): array {}
    }

    final class Statement
    {
        public function toArray(): mixed {}

        public function toJson(): string {}

        public function check(): mixed {}
    }

    final class Unreadable extends Exception
    {
        /** @var mixed the name of the refusal in every language, such as `malformed` */
        public $kind;
    }
}
