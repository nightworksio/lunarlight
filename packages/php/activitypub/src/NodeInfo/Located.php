<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\NodeInfo;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Request;
use Lunarlight\Json\JsonObject;
use SensitiveParameter;

/** Where a server's NodeInfo document is, by its discovery document. */
final readonly class Located
{
    private function __construct(
        /** The version of its schema. */
        #[SensitiveParameter]
        public string $version,
        /** Where it is. */
        #[SensitiveParameter]
        public string $href,
    ) {}

    /**
     * Where the newest schema that `body`, a discovery document read within `limits`, lists is.
     * Links that are not of their type are refused as `shape`, and a document that lists no
     * schema that is read as `no_schema`.
     */
    public static function read(#[SensitiveParameter] string $body, Limits $limits = new Limits()): self
    {
        $root = Read::object($body, $limits);
        $links = Read::member($root, 'links') ?? throw new ActivityPubError('no_schema');
        if (!\is_array($links)) {
            throw new ActivityPubError('shape');
        }
        $found = [];
        foreach ($links as $link) {
            if (!$link instanceof JsonObject) {
                throw new ActivityPubError('shape');
            }
            $rel = Read::text($link, 'rel');
            $href = Read::text($link, 'href');
            $version = $rel === null ? null : NodeInfo::version($rel);
            if ($version !== null && $href !== null) {
                $found[] = new self($version, $href);
            }
        }
        foreach (NodeInfo::VERSIONS as $newest) {
            foreach ($found as $located) {
                if ($located->version === $newest) {
                    return $located;
                }
            }
        }

        throw new ActivityPubError('no_schema');
    }

    /** The request for it, saying it is sent by `agent`, reading no more of the answer than `limits` read. */
    public function fetch(#[SensitiveParameter] string $agent, Limits $limits = new Limits()): Request
    {
        return NodeInfo::asking($this->href, $agent, $limits);
    }
}
