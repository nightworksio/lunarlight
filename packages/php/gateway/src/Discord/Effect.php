<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use Lunarlight\Gateway\GatewayError;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/** What the caller does next, as a session tells it: what {@see Effect::$act} names, with what it needs. */
final readonly class Effect
{
    private function __construct(
        public Act $act,
        /** Where to connect, for {@see Act::Connect}. */
        #[SensitiveParameter]
        public ?string $url = null,
        /** The frame to send, for {@see Act::Send}. */
        public ?SecretText $frame = null,
        /** The code to close with, for {@see Act::Close}. */
        public ?int $code = null,
        /** The event, for {@see Act::Dispatch}. */
        public ?Dispatch $dispatch = null,
        /** Why the session stopped, for {@see Act::Stop}. */
        public ?GatewayError $error = null,
    ) {}

    /** @internal */
    public static function connect(#[SensitiveParameter] string $url): self
    {
        return new self(Act::Connect, url: $url);
    }

    /** @internal */
    public static function send(SecretText $frame): self
    {
        return new self(Act::Send, frame: $frame);
    }

    /** @internal */
    public static function close(int $code): self
    {
        return new self(Act::Close, code: $code);
    }

    /** @internal */
    public static function dispatch(Dispatch $dispatch): self
    {
        return new self(Act::Dispatch, dispatch: $dispatch);
    }

    /** @internal */
    public static function stop(GatewayError $error): self
    {
        return new self(Act::Stop, error: $error);
    }
}
