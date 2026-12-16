<?php

// The classes ext-lunarlight registers for `webhook` where the build carries `webhook-sign`, as PHP
// declares them, for an analysis and for an editor: signing a delivery as its vendor would, and why
// one cannot be signed. Its enum and its exception are under their final names, `Lunarlight\Webhook\`,
// and the other classes under `Lunarlight\Native\Webhook\`. A plain value is a `readonly` property,
// which the extension serves by a getter; what may hold a credential is behind a method. It is never
// loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Webhook {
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
        public function message(): string {}
    }

    /** Why a delivery cannot be signed. */
    final class Unsigned extends \RuntimeException
    {
        public readonly UnsignedReason $reason;

        public function __construct(UnsignedReason $reason) {}
    }
}

namespace Lunarlight\Native\Webhook {
    final class PrivateKey
    {
        public readonly ?string $id;

        public function __construct(#[\SensitiveParameter] string $pem, #[\SensitiveParameter] ?string $id = null) {}
    }

    final class Signer
    {
        public function __construct(
            \Lunarlight\Webhook\Vendor|Scheme|string $vendor,
            #[\SensitiveParameter]
            Key|PrivateKey|string $key,
        ) {}

        /**
         * @return array<string, string>
         *
         * @throws \Lunarlight\Webhook\Unsigned
         */
        public function sign(
            #[\SensitiveParameter]
            string $body,
            ?\DateTimeInterface $at = null,
            #[\SensitiveParameter]
            ?string $id = null,
            ?Sent $sent = null,
        ): array {}
    }
}
