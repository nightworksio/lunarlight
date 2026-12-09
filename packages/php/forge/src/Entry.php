<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use SensitiveParameter;

/** One entry of a tree. */
final readonly class Entry
{
    private function __construct(
        #[SensitiveParameter]
        private string $path,
        #[SensitiveParameter]
        private string $sha,
        private EntryKind $kind,
    ) {}

    /**
     * The entries one page of `forge`'s lists of the tree at `below`, how many it lists in all, and
     * where the listing stands after it.
     *
     * GitHub answers a tree in one page, and cuts it short past its own limit, which it says;
     * Forgejo pages it, and says by `truncated` that there are more pages, which are read as any
     * listing's are; GitLab pages it as any listing.
     *
     * @return array{list<self>, int, Listing::PAGED|Listing::LAST|Listing::CUT}
     *
     * @internal
     */
    public static function page(
        Forge $forge,
        #[SensitiveParameter]
        string $below,
        #[SensitiveParameter]
        string $body,
    ): array {
        $root = Read::root($body);
        $read = [];
        if ($forge === Forge::GitLab) {
            foreach (Read::items($root) as $node) {
                $members = Read::members($node, ['id', 'path', 'mode', 'type']);
                $read[] = [
                    Read::text($members, 'path'),
                    Read::text($members, 'id'),
                    Read::text($members, 'type'),
                    Read::text($members, 'mode'),
                ];
            }
            $end = Listing::PAGED;
        } else {
            $members = Read::members($root, ['tree', 'truncated']);
            $tree = Read::maybe($members, 'tree');
            foreach ($tree === null ? [] : Read::items($tree) as $node) {
                $entry = Read::members($node, ['path', 'mode', 'type', 'sha']);
                $path = Read::text($entry, 'path');
                $read[] = [
                    $below === '' ? $path : "{$below}/{$path}",
                    Read::text($entry, 'sha'),
                    Read::text($entry, 'type'),
                    Read::text($entry, 'mode'),
                ];
            }
            $truncated = Read::flag($members, 'truncated');
            $end = match (true) {
                $forge === Forge::Forgejo => Listing::PAGED,
                $truncated => Listing::CUT,
                default => Listing::LAST,
            };
        }
        $items = [];
        foreach ($read as [$path, $sha, $type, $mode]) {
            $kind = EntryKind::of($type, $mode);
            if ($kind !== null) {
                $items[] = new self($path, $sha, $kind);
            }
        }

        return [$items, \count($read), $end];
    }

    /** Its path, from the repository's root. */
    public function path(): string
    {
        return $this->path;
    }

    /** The sha of its object: a blob's, a tree's, or a submodule's commit. */
    public function sha(): string
    {
        return $this->sha;
    }

    /** What it is. */
    public function kind(): EntryKind
    {
        return $this->kind;
    }
}
