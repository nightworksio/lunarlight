<?php

// The classes ext-lunarlight registers for `webhook` where the build carries `webhook-sign`, as PHP
// declares them, for an analysis and for an editor, under `Lunarlight\Webhook\`: signing a delivery
// as its vendor would, and why one cannot be signed. A plain value is a `readonly` property, which
// the extension serves by a getter; a key is behind a method, and a dump shows its redaction. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Webhook {
    use DateTimeInterface;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;

    /** Why a delivery cannot be signed. */
    enum UnsignedReason: string
    {
        case Presented = 'presented';
        case WrongKey = 'wrong_key';
        case UnusableKey = 'unusable_key';
        case Unaddressed = 'unaddressed';
        case NoId = 'no_id';
        case NoKeyId = 'no_key_id';
        case Time = 'time';
        case Encoding = 'encoding';
        case Label = 'label';
        case Unwritable = 'unwritable';

        /** What a refusal to sign says, in the engine's words. */
        public function message(): string
        {
        }
    }

    /** Why a delivery cannot be signed. */
    final class Unsigned extends RuntimeException implements Explain, Refusal
    {
        public readonly UnsignedReason $reason;

        public function __construct(UnsignedReason $reason)
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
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

    final class PrivateKey
    {
        public readonly ?string $id;

        /**
         * The key whose PEM is `pem`, read as it is made, with the id the signature covers.
         *
         * @throws Unsigned of `unusable_key` where `pem` is not the PEM of a private key that can be read
         */
        public function __construct(#[SensitiveParameter] string $pem, #[SensitiveParameter] ?string $id = null)
        {
        }

        /** @return array{id: ?string, pem: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }

    final class Signer
    {
        public function __construct(
            Vendor|Scheme|string $vendor,
            #[SensitiveParameter]
            Key|PrivateKey|string $key,
        ) {
        }

        /**
         * @return array<string, string>
         *
         * @throws Unsigned
         */
        public function sign(
            #[SensitiveParameter]
            string $body,
            ?DateTimeInterface $at = null,
            #[SensitiveParameter]
            ?string $id = null,
            ?Sent $sent = null,
        ): array {
        }

        /** @return array{scheme: string, key: string} what it holds, each credential as its redaction */
        public function __debugInfo(): array
        {
        }
    }
}
