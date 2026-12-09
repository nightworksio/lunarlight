<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;

/**
 * Why a push request was not written: what was wrong, and the refusal of a key or of the
 * implementation of the ports beneath it where that is why. Nothing was sent to the push service.
 *
 * It never holds what was refused: an endpoint and a subscription's keys are a capability to push
 * to one person's browser, so it names what kind of thing was wrong, as the Rust crate's does.
 */
final class WebPushError extends RuntimeException implements Explain
{
    /** What every refusal means: nothing went to the push service. */
    private const string UNSENT = 'Nothing was sent to the push service.';

    /** What went wrong, in `snake_case`: the name of its {@see Kind}, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        /** What went wrong. */
        public readonly Kind $reason,
        /** The refusal of a browser's key, where that is why. */
        public readonly ?KeyError $key = null,
        /** The refusal of the implementation of the ports, where that is why. */
        public readonly ?CryptoError $crypto = null,
    ) {
        $this->kind = $reason->value;
        $cause = $key ?? $crypto;
        parent::__construct(
            $cause === null ? $reason->says() : "{$reason->says()}: {$cause->getMessage()}",
            previous: $cause,
        );
    }

    public function explain(Code $code): Problem
    {
        [$what, $todo] = match ($this->reason) {
            Kind::Endpoint => [
                "The subscription's endpoint is not a push service's URL.",
                'Drop the subscription, and ask the browser to subscribe again: a push service\'s endpoint is an '
                    . 'https URL with a host and no login.',
            ],
            Kind::Subscription => [
                'The subscription is not one a browser writes.',
                "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh "
                    . 'and auth.',
            ],
            Kind::Keys => [
                "The subscription's keys cannot be read.",
                'Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as '
                    . 'it wrote them, in base64url.',
            ],
            Kind::Topic => [
                'The topic is not one a push service takes.',
                'Name the topic with 1 to 32 letters, digits, - and _.',
            ],
            Kind::Ttl => [
                'The message is asked to be kept longer than a push service reads.',
                'Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most '
                    . 'whatever it is asked.',
            ],
            Kind::TooLong => [
                'The message is too long for one push.',
                'Send less in the message, or less padding, and have the service worker fetch the rest when it '
                    . 'arrives.',
            ],
            Kind::Lifetime => [
                'The VAPID token would not last as long as a push service allows.',
                'Have each token last at least a second and at most 24 hours; 12 hours is usual.',
            ],
            Kind::Sealing => [
                'The message could not be sealed for the browser.',
                'Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send '
                    . 'from a host that has a source of random bytes.',
            ],
            Kind::Signing => [
                "The VAPID token could not be signed with the application server's key.",
                'Give the key with its own public half, as the Web Push library that made it wrote the pair.',
            ],
        };

        return new Problem($code, $what, self::UNSENT, $todo)->withDetail($this->getMessage());
    }
}
