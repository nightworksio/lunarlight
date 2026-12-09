<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/**
 * A file on a branch, as the forge holds it.
 *
 * A dump shows its content by its length alone: a file may hold anything, a credential among it.
 */
final readonly class File
{
    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        private string $path,
        #[SensitiveParameter]
        private string $sha,
        private Revision $revision,
        #[SensitiveParameter]
        private string $content,
    ) {}

    /** Its path, from the repository's root. */
    public function path(): string
    {
        return $this->path;
    }

    /** The sha of its blob, the hash of its content. */
    public function sha(): string
    {
        return $this->sha;
    }

    /** What a write names to replace or remove it. */
    public function revision(): Revision
    {
        return $this->revision;
    }

    /** Its bytes. */
    public function content(): string
    {
        return $this->content;
    }

    /** @return array{path: string, sha: string, revision: string, content: string} */
    public function __debugInfo(): array
    {
        return [
            'path' => $this->path,
            'sha' => $this->sha,
            'revision' => $this->revision->asStr(),
            'content' => \strlen($this->content) . ' bytes',
        ];
    }
}
