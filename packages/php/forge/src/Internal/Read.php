<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Moment;
use Lunarlight\Forge\Repository;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits;
use Lunarlight\Json\Node;
use SensitiveParameter;

/**
 * A forge's answer read as the Rust crate reads it into its types, by name: a member it names is
 * read as the type it names, a member it does not name is passed over, and a member it names
 * written twice is refused. Whatever is not as it is read is {@see Kind::Malformed}.
 *
 * @internal
 */
final class Read
{
    /**
     * The arrays and objects open at once that the Rust crate's reader takes: it refuses the
     * 128th.
     */
    private const int DEPTH = 127;

    /** What GitLab writes after the time of day in a webhook's times, which are in UTC. */
    private const string GITLAB_UTC = ' UTC';

    /** The value `body` is, read whole, where it is JSON. */
    public static function root(#[SensitiveParameter] string $body): Node
    {
        try {
            return Json::parse($body, new Limits()->bytes(\strlen($body))->depth(self::DEPTH))->root();
        } catch (JsonError) {
            throw self::malformed();
        }
    }

    /**
     * The members of the object `node` is, by their keys, where none of `known` is written twice.
     *
     * @param list<string> $known
     *
     * @return array<string, Node>
     */
    public static function members(Node $node, #[SensitiveParameter] array $known): array
    {
        $children = $node->kind === 'object' ? $node->children() : throw self::malformed();
        $members = [];
        foreach ($children as $member) {
            $name = $member->name();
            if ($member->shadowed && \in_array($name, $known, true)) {
                throw self::malformed();
            }
            $members[$name] = $member;
        }

        return $members;
    }

    /**
     * The items of the list `node` is.
     *
     * @return list<Node>
     */
    public static function items(Node $node): array
    {
        return $node->kind === 'array' ? $node->children() : throw self::malformed();
    }

    /**
     * The member `name`, where it is written and is not `null`.
     *
     * @param array<string, Node> $members
     */
    public static function maybe(#[SensitiveParameter] array $members, string $name): ?Node
    {
        $member = $members[$name] ?? null;

        return $member === null || $member->kind === 'null' ? null : $member;
    }

    /**
     * The member `name`, which is written, and is not `null` unless it may be.
     *
     * @param array<string, Node> $members
     */
    public static function needed(#[SensitiveParameter] array $members, string $name): Node
    {
        return self::maybe($members, $name) ?? throw self::malformed();
    }

    /** @param array<string, Node> $members */
    public static function text(#[SensitiveParameter] array $members, string $name): string
    {
        return self::textOf(self::needed($members, $name));
    }

    /** @param array<string, Node> $members */
    public static function maybeText(#[SensitiveParameter] array $members, string $name): ?string
    {
        $member = self::maybe($members, $name);

        return $member === null ? null : self::textOf($member);
    }

    /** What the string `node` is says. */
    public static function textOf(Node $node): string
    {
        return $node->kind === 'string' && \is_string($node->said()) ? $node->said() : throw self::malformed();
    }

    /**
     * The member `name`, a whole number of none or more, written as one, and no larger than
     * {@see Repository::MOST_NUMBER}, as every language reads one alike.
     *
     * @param array<string, Node> $members
     */
    public static function number(#[SensitiveParameter] array $members, string $name): int
    {
        $member = self::needed($members, $name);
        $written = $member->kind === 'number' && \is_string($member->said()) ? $member->said() : '';
        if (preg_match('/^(?:0|[1-9][0-9]{0,15})\z/', $written) !== 1) {
            throw self::malformed();
        }
        $number = (int) $written;

        return $number > Repository::MOST_NUMBER ? throw self::malformed() : $number;
    }

    /**
     * The member `name`, a number as {@see Read::number()} reads one, where it is written and is not
     * `null`.
     *
     * @param array<string, Node> $members
     */
    public static function maybeNumber(#[SensitiveParameter] array $members, string $name): ?int
    {
        return self::maybe($members, $name) === null ? null : self::number($members, $name);
    }

    /**
     * The member `name`, a bool, and false where it is not written. One written as `null` is no
     * bool.
     *
     * @param array<string, Node> $members
     */
    public static function flag(#[SensitiveParameter] array $members, string $name): bool
    {
        if (!\array_key_exists($name, $members)) {
            return false;
        }

        return self::flagOf($members[$name]);
    }

    /**
     * The member `name`, a bool, where it is written and is not `null`.
     *
     * @param array<string, Node> $members
     */
    public static function maybeFlag(#[SensitiveParameter] array $members, string $name): ?bool
    {
        $member = self::maybe($members, $name);

        return $member === null ? null : self::flagOf($member);
    }

    /**
     * The member `name`, a list, and none where it is not written. One written as `null` is no
     * list.
     *
     * @param array<string, Node> $members
     *
     * @return list<Node>
     */
    public static function listed(#[SensitiveParameter] array $members, string $name): array
    {
        return \array_key_exists($name, $members) ? self::items($members[$name]) : [];
    }

    /**
     * The member `name`, a list of texts, and none where it is not written.
     *
     * @param array<string, Node> $members
     *
     * @return list<string>
     */
    public static function texts(#[SensitiveParameter] array $members, string $name): array
    {
        $texts = [];
        foreach (self::listed($members, $name) as $item) {
            $texts[] = self::textOf($item);
        }

        return $texts;
    }

    /**
     * The names of the labels GitHub and Forgejo list as `labels`, each an object that names one.
     *
     * @param array<string, Node> $members
     *
     * @return list<string>
     */
    public static function labels(#[SensitiveParameter] array $members): array
    {
        $names = [];
        foreach (self::listed($members, 'labels') as $label) {
            $names[] = self::text(self::members($label, ['name']), 'name');
        }

        return $names;
    }

    /** The moment `text` writes, as RFC 3339 does, with any offset. */
    public static function at(#[SensitiveParameter] string $text): Moment
    {
        return Moment::parse($text) ?? throw self::malformed();
    }

    /**
     * The moment `text` writes, as RFC 3339 does, with any offset, or as GitLab writes most of the
     * times in its webhooks, a date and a time of day in UTC parted by a space and followed by
     * ` UTC`: `2026-10-28 21:42:40 UTC`.
     */
    public static function hookAt(#[SensitiveParameter] string $text): Moment
    {
        if (str_ends_with($text, self::GITLAB_UTC)) {
            $civil = substr($text, 0, -\strlen(self::GITLAB_UTC));
            $space = strpos($civil, ' ');
            if ($space !== false) {
                return self::at(substr($civil, 0, $space) . 'T' . substr($civil, $space + 1) . 'Z');
            }
        }

        return self::at($text);
    }

    /** The moment `text` writes as {@see Read::hookAt()} reads one, where it writes one. */
    public static function hookAtAny(#[SensitiveParameter] ?string $text): ?Moment
    {
        return $text === null ? null : self::hookAt($text);
    }

    /** The moment `text` writes, where it writes one. */
    public static function atAny(#[SensitiveParameter] ?string $text): ?Moment
    {
        return $text === null ? null : self::at($text);
    }

    /**
     * The full path of the repository GitHub, Forgejo and Gitea name as `repository` in a webhook
     * delivery.
     *
     * @param array<string, Node> $members
     */
    public static function repository(#[SensitiveParameter] array $members): string
    {
        return self::text(self::members(self::needed($members, 'repository'), ['full_name']), 'full_name');
    }

    /**
     * The full path of the project GitLab names as `project` in a webhook delivery.
     *
     * @param array<string, Node> $members
     */
    public static function project(#[SensitiveParameter] array $members): string
    {
        return self::text(
            self::members(self::needed($members, 'project'), ['path_with_namespace']),
            'path_with_namespace',
        );
    }

    public static function malformed(): ForgeError
    {
        return new ForgeError(Kind::Malformed);
    }

    /** What the bool `node` is says: a node says a bool where it is one, and only then. */
    private static function flagOf(Node $node): bool
    {
        return \is_bool($node->said()) ? $node->said() : throw self::malformed();
    }
}
