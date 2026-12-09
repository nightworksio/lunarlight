<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\Base;
use Lunarlight\Http\HostName;
use Lunarlight\Http\Url;
use SensitiveParameter;

/**
 * What an ActivityPub id may be, and the origin it is on: an HTTPS URL with no port by default,
 * and a plain HTTP one or one with a port where a server under test is reached so.
 *
 * An id is the URL a document is fetched from and the one name it is known by, so ids are
 * compared as they are written. Were two spellings of one URL taken, a check that an id is on an
 * origin could pass for one spelling while the fetch reached another. So an id is taken only where
 * it is written exactly as the WHATWG URL parser writes it back: its scheme and host in lower
 * case, no dot segment, and no default port. Its host is a name, never an
 * address, and it carries no user or password, which would be sent to whoever serves the id.
 *
 * The host is held to the host-name grammar `HostName` reads, as a WebFinger account's is, and
 * not to the URL parser's wider one: a label is letters, digits and hyphens, at most 63 bytes,
 * neither beginning nor ending with a hyphen. The URL parser takes `_` and a label of any
 * length, which a resolver refuses or another server reads apart, so an id with such a host would
 * name a document no one can fetch alike. The root's dot is no part of an id either:
 * `social.example.` is a second spelling of `social.example`.
 */
final readonly class Ids
{
    public function __construct(private bool $http = false, private bool $ports = false) {}

    /** With plain HTTP taken as well, as a server under test is reached. */
    public function withHttp(): self
    {
        return new self(true, $this->ports);
    }

    /** With a port named in the id taken as well. */
    public function withPorts(): self
    {
        return new self($this->http, true);
    }

    public function http(): bool
    {
        return $this->http;
    }

    public function ports(): bool
    {
        return $this->ports;
    }

    /**
     * The origin of `id`, its scheme, its host and any port, where `id` is one these rules take. It
     * is written as the http package writes an origin, so that one origin is compared with
     * another of one writer.
     */
    public function origin(#[SensitiveParameter] string $id): ?string
    {
        $url = $this->url($id);

        return $url === null ? null : Base::originOf($url->href());
    }

    /** `id` read as the URL parser reads it, where these rules take it. */
    private function url(#[SensitiveParameter] string $id): ?Url
    {
        $url = Url::parse($id);
        $sound = $url !== null
            && ($url->scheme() === 'https' || ($this->http && $url->scheme() === 'http'))
            && $url->named()
            && $url->href() === $id
            && ($this->ports || $url->port() === null)
            && !$url->hasLogin()
            && HostName::is($url->host())
            && !str_ends_with($url->host(), '.');

        return $sound ? $url : null;
    }

    /** Whether `one` and `other` are both ids these rules take, on one origin. */
    public function sameOrigin(#[SensitiveParameter] string $one, #[SensitiveParameter] string $other): bool
    {
        $origin = $this->origin($one);

        return $origin !== null && $origin === $this->origin($other);
    }

    /**
     * The host and any port of `url`, as its `Host` header names it.
     *
     * @internal
     */
    public static function authorityOf(Url $url): string
    {
        return $url->port() === null ? $url->host() : "{$url->host()}:{$url->port()}";
    }

    /**
     * The document `id` is read from: the id without its fragment. A key's id is most often its
     * actor's id and `#main-key`.
     */
    public static function documentOf(#[SensitiveParameter] string $id): string
    {
        $at = strpos($id, '#');

        return $at === false ? $id : substr($id, 0, $at);
    }
}
