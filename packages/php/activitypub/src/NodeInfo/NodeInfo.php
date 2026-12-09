<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\NodeInfo;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\ActivityPub\Internal\Write;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\Http\Request;
use Lunarlight\Json\JsonObject;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * What a server's NodeInfo document says of it: what software it runs and how many use it, found
 * through the discovery document at {@see NodeInfo::WELL_KNOWN}, read and written.
 *
 * Servers write versions 1.0 to 2.2 of the schema, and the newest that a server lists is read.
 * The members every version has alike are read: what a server leaves out is left out, and none is
 * guessed.
 */
final readonly class NodeInfo
{
    /** Where a server lists its NodeInfo documents. */
    public const string WELL_KNOWN = '/.well-known/nodeinfo';

    /** The schemas read, newest first, by the version each names. */
    public const array VERSIONS = ['2.2', '2.1', '2.0', '1.1', '1.0'];

    /** What a schema's relation starts with, before its version. */
    private const string SCHEMA = 'http://nodeinfo.diaspora.software/ns/schema/';

    /** @param list<string> $protocols */
    public function __construct(
        /** The version of the schema it is written in. */
        #[SensitiveParameter]
        public string $version,
        public Software $software,
        /** The protocols it speaks, such as `activitypub`. */
        #[SensitiveParameter]
        public array $protocols = [],
        /** Whether anyone may sign up, where it says. */
        public ?bool $openRegistrations = null,
        public Usage $usage = new Usage(),
        /** Its name, as its `metadata.nodeName` gives it, where it does. */
        #[SensitiveParameter]
        public ?string $nodeName = null,
    ) {}

    /**
     * The request for `host`'s discovery document, saying it is sent by `agent`, reading no more of
     * the answer than `limits` read.
     */
    public static function discover(
        #[SensitiveParameter]
        string $host,
        #[SensitiveParameter]
        string $agent,
        Limits $limits = new Limits(),
    ): Request {
        return self::asking("https://{$host}" . self::WELL_KNOWN, $agent, $limits);
    }

    /**
     * The discovery document of a server whose NodeInfo document, in schema 2.1, is at `href`, to
     * be served at {@see NodeInfo::WELL_KNOWN}.
     */
    public static function links(#[SensitiveParameter] string $href): string
    {
        $link = Write::object([['rel', Write::string(self::SCHEMA . '2.1')], ['href', Write::string($href)]]);

        return Write::object([['links', Write::array([$link])]]);
    }

    /**
     * The document `body` is, read within `limits`.
     *
     * The protocols are a list from version 2.0 on, and before that an object of the ones it
     * takes in and the ones it sends out, which are read as one list. A document that names no
     * version or no software's name is refused as `missing`, and a member read that is not of its
     * type as `shape`.
     */
    public static function read(#[SensitiveParameter] string $body, Limits $limits = new Limits()): self
    {
        $root = Read::object($body, $limits);
        // Software that is not there names no name, and is refused as `missing` for that.
        $found = Read::member($root, 'software');
        $software = new Software(
            Read::required($found, 'name'),
            Read::text($found, 'version'),
            Read::text($found, 'repository'),
            Read::text($found, 'homepage'),
        );
        $protocols = self::protocolsOf(Read::member($root, 'protocols'));
        $open = Read::member($root, 'openRegistrations');
        if ($open !== null && !\is_bool($open)) {
            throw new ActivityPubError('shape');
        }
        $usage = Read::member($root, 'usage');
        $users = Read::member($usage, 'users');
        $counted = new Usage(
            Read::count($users, 'total'),
            Read::count($users, 'activeHalfyear'),
            Read::count($users, 'activeMonth'),
            Read::count($usage, 'localPosts'),
        );
        $metadata = Read::member($root, 'metadata');
        $nodeName = $metadata instanceof JsonObject ? Read::text($metadata, 'nodeName') : null;

        return new self(Read::required($root, 'version'), $software, $protocols, $open, $counted, $nodeName);
    }

    /**
     * The document as JSON text, written in schema 2.1, to be served at the `href` of
     * {@see NodeInfo::links()}: its members in the order the schema lists them, as the Rust crate
     * writes it.
     */
    public function toJson(): string
    {
        $software = $this->software;
        $usage = $this->usage;
        $number = static fn(?int $count): ?string => $count === null ? null : (string) $count;

        return Write::object([
            ['version', Write::string('2.1')],
            ['software', Write::object([
                ['name', Write::string($software->name)],
                ['version', Write::maybe($software->version)],
                ['repository', Write::maybe($software->repository)],
                ['homepage', Write::maybe($software->homepage)],
            ])],
            ['protocols', Write::array(array_map(Write::string(...), $this->protocols))],
            ['services', Write::object([['inbound', '[]'], ['outbound', '[]']])],
            ['openRegistrations', ($this->openRegistrations ?? false) ? 'true' : 'false'],
            ['usage', Write::object([
                ['users', Write::object([
                    ['total', $number($usage->users)],
                    ['activeHalfyear', $number($usage->activeHalfYear)],
                    ['activeMonth', $number($usage->activeMonth)],
                ])],
                ['localPosts', $number($usage->localPosts)],
            ])],
            ['metadata', Write::object([['nodeName', Write::maybe($this->nodeName)]])],
        ]);
    }

    /**
     * The version of a schema `rel` names, where it names one that is read. The relation is
     * written over HTTP; some servers write it over HTTPS, which is read as the same.
     *
     * @internal
     */
    public static function version(#[SensitiveParameter] string $rel): ?string
    {
        foreach ([self::SCHEMA, 'https:' . substr(self::SCHEMA, 5)] as $schema) {
            if (str_starts_with($rel, $schema)) {
                $rest = substr($rel, \strlen($schema));

                return \in_array($rest, self::VERSIONS, true) ? $rest : null;
            }
        }

        return null;
    }

    /**
     * A `GET` of `url`, asking for JSON, saying it is sent by `agent`, reading no more than
     * `limits` read.
     *
     * @internal
     */
    public static function asking(
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        string $agent,
        Limits $limits,
    ): Request {
        return new Request(
            'GET',
            $url,
            [['Accept', SecretText::of('application/json')], ['User-Agent', SecretText::of($agent)]],
            mostBytes: $limits->mostBytes(),
        );
    }

    /**
     * The protocols `found` lists: a list, or an object of the ones taken in and sent out.
     *
     * @return list<string>
     */
    private static function protocolsOf(#[SensitiveParameter] mixed $found): array
    {
        if ($found === null) {
            return [];
        }
        if (\is_array($found)) {
            return Read::strings($found);
        }
        if (!$found instanceof JsonObject) {
            throw new ActivityPubError('shape');
        }
        $both = [];
        foreach (['inbound', 'outbound'] as $side) {
            $listed = Read::member($found, $side);
            if ($listed !== null) {
                $both = [...$both, ...Read::strings($listed)];
            }
        }
        // A protocol listed both ways, one right after the other, is one.
        $kept = [];
        foreach ($both as $one) {
            if ($kept === [] || $kept[\count($kept) - 1] !== $one) {
                $kept[] = $one;
            }
        }

        return $kept;
    }
}
