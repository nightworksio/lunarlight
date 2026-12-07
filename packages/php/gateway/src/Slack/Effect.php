<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Request;
use Lunarlight\Secret\SecretText;

/**
 * What the caller does next, as a session tells it: what {@see Effect::$act} names, with what it
 * needs. A session holds two connections while it renews one, so each effect that concerns a
 * connection names it by its link, the number the session gave it: the first is 1, and each after
 * it one more.
 */
final readonly class Effect
{
    private function __construct(
        public Act $act,
        /** The connection, for {@see Act::Connect}, {@see Act::Send} and {@see Act::Close}. */
        public ?int $link = null,
        /** The request to send, for {@see Act::Open}. */
        public ?Request $request = null,
        /** Where to connect, for {@see Act::Connect}. */
        public ?SecretText $address = null,
        /** The frame to send, for {@see Act::Send}. */
        public ?SecretText $frame = null,
        /** The code to close with, for {@see Act::Close}. */
        public ?int $code = null,
        /** How many connections the app holds, for {@see Act::Hello}, where Slack said. */
        public ?int $connections = null,
        /** The delivery, for {@see Act::Envelope}. */
        public ?Envelope $envelope = null,
        /** Why the session stopped, for {@see Act::Stop}. */
        public ?GatewayError $error = null,
    ) {}

    /** @internal */
    public static function open(Request $request): self
    {
        return new self(Act::Open, request: $request);
    }

    /** @internal */
    public static function connect(int $link, SecretText $address): self
    {
        return new self(Act::Connect, link: $link, address: $address);
    }

    /** @internal */
    public static function send(int $link, SecretText $frame): self
    {
        return new self(Act::Send, link: $link, frame: $frame);
    }

    /** @internal */
    public static function close(int $link, int $code): self
    {
        return new self(Act::Close, link: $link, code: $code);
    }

    /** @internal */
    public static function hello(?int $connections): self
    {
        return new self(Act::Hello, connections: $connections);
    }

    /** @internal */
    public static function envelope(Envelope $envelope): self
    {
        return new self(Act::Envelope, envelope: $envelope);
    }

    /** @internal */
    public static function stop(GatewayError $error): self
    {
        return new self(Act::Stop, error: $error);
    }
}
