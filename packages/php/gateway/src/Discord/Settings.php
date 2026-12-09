<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Gateway\Kind;
use Lunarlight\Gateway\Limits;
use Lunarlight\Http\Url;
use SensitiveParameter;
use ValueError;

/** Where a session connects and resumes, how long it waits before it connects again, and how much it reads. */
final class Settings
{
    /** @internal Where the first connection opens. */
    public private(set) Url $gateway;

    /** @internal The query every connection opens with. */
    public private(set) ?string $query = 'v=10&encoding=json';

    /**
     * @internal The domains a session resumes under.
     *
     * @var list<string>
     */
    public private(set) array $domains = [Session::DOMAIN];

    /** @internal How long it waits before it connects again. */
    public private(set) Backoff $backoff;

    /** @internal How long it waits for Discord's greeting, in microseconds. */
    public private(set) int $hello = Session::HELLO_WITHIN * 1000;

    /** @internal How much of a frame it reads. */
    public private(set) Limits $limits;

    public function __construct()
    {
        $this->gateway = Address::wss(Session::GATEWAY);
        $this->backoff = Backoff::standard();
        $this->limits = new Limits();
    }

    /**
     * The same, connecting first at `url`, as `GET /gateway/bot` answers it, with the query of
     * {@see Session::GATEWAY} where it names none. A session resumes with the same query.
     *
     * @throws GatewayError {@see Kind::BadUrl} where `url` is not a `wss` URL with a host and no login
     */
    public function gateway(#[SensitiveParameter] string $url): self
    {
        $read = Address::wss($url);
        $settings = clone $this;
        $settings->query = $read->query() ?? $this->query;
        $settings->gateway = $read->query() === null ? $read->withQuery($settings->query) : $read;

        return $settings;
    }

    /**
     * The same, resuming under `names` alone, as where a proxy stands in front of Discord.
     *
     * @param list<string> $names
     *
     * @throws ValueError naming one that is not a host name
     */
    public function domains(#[SensitiveParameter] array $names): self
    {
        $settings = clone $this;
        $settings->domains = Address::hostNames($names);

        return $settings;
    }

    /** The same, waiting before it connects again as `backoff` says. */
    public function backoff(Backoff $backoff): self
    {
        $settings = clone $this;
        $settings->backoff = $backoff;

        return $settings;
    }

    /**
     * The same, closing a connection Discord has not greeted within `milliseconds` of the session
     * asking for it, and connecting again after a wait.
     *
     * @throws ValueError where `milliseconds` is below 0 or longer than {@see Backoff::MOST}
     */
    public function helloWithin(int $milliseconds): self
    {
        $settings = clone $this;
        $settings->hello = Time::chosen($milliseconds, 'the wait for a greeting');

        return $settings;
    }

    /** The same, reading each frame within `limits`. */
    public function limits(Limits $limits): self
    {
        $settings = clone $this;
        $settings->limits = $limits;

        return $settings;
    }
}
