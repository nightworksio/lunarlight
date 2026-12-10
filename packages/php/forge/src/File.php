<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A file on a branch, as the forge holds it.
 *
 * A dump shows its content by its length alone: a file may hold anything, a credential among it.
 * It is held in a `SensitiveParameterValue` and read through {@see File::content()}, so neither
 * `var_export`, a cast to an array nor `json_encode` reads it, and a file is not serialised.
 */
final readonly class File
{
    /** Its bytes, out of every dump's reach. */
    private SensitiveParameterValue $content;

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        private string $path,
        #[SensitiveParameter]
        private string $sha,
        private Revision $revision,
        #[SensitiveParameter]
        string $content,
    ) {
        $this->content = new SensitiveParameterValue($content);
    }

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
        /** @var string */
        return $this->content->getValue();
    }

    /** @return array{path: string, sha: string, revision: string, content: string} */
    public function __debugInfo(): array
    {
        return [
            'path' => $this->path,
            'sha' => $this->sha,
            'revision' => $this->revision->asStr(),
            'content' => \strlen($this->content()) . ' bytes',
        ];
    }
}
