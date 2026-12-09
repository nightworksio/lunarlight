<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Bytes\Lists;
use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** An account on a forge: who opened, merged or wrote something. */
final readonly class Account
{
    /** The kind of account GitHub names a bot's or an app's. */
    private const string BOT = 'Bot';

    /** What a bot's login ends with, on Forgejo too, which names no account kind. */
    private const string BOT_SUFFIX = '[bot]';

    /** What a GitLab project's or group's access token bot's username holds. */
    private const string TOKEN_BOT = '_bot_';

    /** What a GitLab service's bot's username ends with. */
    private const array GITLAB_BOT_ENDS = ['-bot', '[bot]'];

    private function __construct(#[SensitiveParameter] private string $login, private bool $bot) {}

    /**
     * The account `node` describes, as `forge` names one: GitHub's and Forgejo's `login` and
     * `type`, GitLab's `username`.
     */
    private static function read(Forge $forge, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            $username = Read::text(Read::members($node, ['username']), 'username');
            $bot = str_contains($username, self::TOKEN_BOT)
                || Lists::any(self::GITLAB_BOT_ENDS, static fn(
                    #[SensitiveParameter]
                    string $end,
                ): bool => str_ends_with($username, $end));

            return new self($username, $bot);
        }
        $members = Read::members($node, ['login', 'type']);
        $login = Read::text($members, 'login');

        return new self(
            $login,
            Read::maybeText($members, 'type') === self::BOT || str_ends_with($login, self::BOT_SUFFIX),
        );
    }

    /**
     * The account `node` describes, where it describes one and is not `null`.
     *
     * @internal
     */
    public static function maybe(Forge $forge, ?Node $node): ?self
    {
        return $node === null ? null : self::read($forge, $node);
    }

    /** Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. */
    public function login(): string
    {
        return $this->login;
    }

    /**
     * Whether it is a bot's or an app's, as each forge marks one: GitHub's account of the kind
     * `Bot`; a login ending in `[bot]`, as GitHub's apps and Forgejo's bots are named; and on
     * GitLab a project's or a group's access token's bot, whose username holds `_bot_`, or one
     * ending in `-bot`.
     */
    public function bot(): bool
    {
        return $this->bot;
    }
}
