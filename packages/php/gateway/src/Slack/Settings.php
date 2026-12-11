<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Gateway\Limits;
use SensitiveParameter;
use ValueError;

/** Where a session asks for a connection, where it connects, how long it waits, and how much it reads. */
final class Settings
{
    /** @internal Where the Web API is, ending in `/`. */
    public private(set) string $api = Session::API . '/';

    /**
     * @internal The domains a session connects under.
     *
     * @var list<string>
     */
    public private(set) array $domains = [Session::DOMAIN];

    /** @internal How long it waits before it asks again. */
    public private(set) Backoff $backoff;

    /** @internal How long it waits for Slack's greeting, in microseconds. */
    public private(set) int $hello = Session::HELLO_WITHIN * 1000;

    /** @internal How long before a connection ends it asks for the next, in microseconds. */
    public private(set) int $renew = Session::RENEW_BEFORE * 1000;

    /** @internal How much of a frame it reads. */
    public private(set) Limits $limits;

    public function __construct()
    {
        $this->backoff = Backoff::standard();
        $this->limits = new Limits();
    }

    /**
     * The same, asking for a connection of the Web API at `api`, as where a proxy or a test server
     * stands in for Slack's.
     */
    public function api(#[SensitiveParameter] string $api): self
    {
        $settings = clone $this;
        $settings->api = str_ends_with($api, '/') ? $api : "{$api}/";

        return $settings;
    }

    /**
     * The same, connecting under `names` alone.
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

    /** The same, waiting before it asks again as `backoff` says. */
    public function backoff(Backoff $backoff): self
    {
        $settings = clone $this;
        $settings->backoff = $backoff;

        return $settings;
    }

    /**
     * The same, closing a connection Slack has not greeted within `milliseconds` of the session
     * connecting, and asking for another after a wait.
     *
     * @throws ValueError where `milliseconds` is below 0 or longer than {@see Backoff::MOST}
     */
    public function helloWithin(int $milliseconds): self
    {
        $settings = clone $this;
        $settings->hello = Time::chosen($milliseconds, 'the wait for a greeting');

        return $settings;
    }

    /**
     * The same, asking for the connection that is to take over `milliseconds` before Slack said the
     * one held ends, and never sooner than halfway through its lifetime.
     *
     * @throws ValueError where `milliseconds` is below 0 or longer than {@see Backoff::MOST}
     */
    public function renewBefore(int $milliseconds): self
    {
        $settings = clone $this;
        $settings->renew = Time::chosen($milliseconds, 'the margin before a connection ends');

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
