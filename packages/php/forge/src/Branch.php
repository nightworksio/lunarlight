<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use SensitiveParameter;

/** A branch, as any of the forges describes it. */
final readonly class Branch
{
    /**
     * What a branch is named under, as a reference.
     *
     * @internal
     */
    public const string HEADS = 'refs/heads/';

    private function __construct(
        #[SensitiveParameter]
        private string $name,
        #[SensitiveParameter]
        private string $sha,
        private bool $protected,
    ) {}

    /**
     * The branch `forge` answered with.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): self
    {
        $members = Read::members(Read::root($body), ['name', 'commit', 'protected']);
        $commit = Read::members(Read::needed($members, 'commit'), [$forge === Forge::GitHub ? 'sha' : 'id']);

        return new self(
            Read::text($members, 'name'),
            Read::text($commit, $forge === Forge::GitHub ? 'sha' : 'id'),
            Read::flag($members, 'protected'),
        );
    }

    /**
     * The branch `forge` answered it made: on GitHub the reference it made, and elsewhere the branch.
     *
     * @internal
     */
    public static function made(Forge $forge, #[SensitiveParameter] string $body): self
    {
        if ($forge !== Forge::GitHub) {
            return self::one($forge, $body);
        }
        $members = Read::members(Read::root($body), ['ref', 'object']);
        $name = Read::text($members, 'ref');
        $sha = Read::text(Read::members(Read::needed($members, 'object'), ['sha']), 'sha');
        if (!str_starts_with($name, self::HEADS)) {
            throw Read::malformed();
        }

        return new self(substr($name, \strlen(self::HEADS)), $sha, false);
    }

    /** Its name. */
    public function name(): string
    {
        return $this->name;
    }

    /** The sha of the commit it is at. */
    public function sha(): string
    {
        return $this->sha;
    }

    /**
     * Whether a rule of the forge's protects it, as the forge says; a branch just made is said to be
     * unprotected on GitHub, whose answer to making one says nothing of it.
     */
    public function protected(): bool
    {
        return $this->protected;
    }
}
