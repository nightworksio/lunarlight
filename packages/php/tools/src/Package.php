<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

/** A PHP package of this repository, as its composer.json describes it. */
final readonly class Package
{
    /** @param array<mixed> $manifest */
    private function __construct(
        public string $component,
        public string $directory,
        public array $manifest,
    ) {}

    /** @return list<self> */
    public static function all(): array
    {
        $packages = [];
        foreach (Files::matching(\dirname(__DIR__, 2) . '/*/composer.json') as $path) {
            $manifest = json_decode(Files::read($path), true, flags: JSON_THROW_ON_ERROR);
            \assert(\is_array($manifest));
            $directory = \dirname($path);
            $packages[] = new self(basename($directory), $directory, $manifest);
        }

        return $packages;
    }

    /**
     * Where the classes of each namespace are, the tests among them.
     *
     * @return array<string, string>
     */
    public function namespaces(): array
    {
        $namespaces = [];
        foreach (['autoload', 'autoload-dev'] as $section) {
            $autoload = $this->manifest[$section] ?? null;
            $psr4 = \is_array($autoload) ? $autoload['psr-4'] ?? null : null;
            foreach (\is_array($psr4) ? $psr4 : [] as $namespace => $directory) {
                if (\is_string($namespace) && \is_string($directory)) {
                    $namespaces[$namespace] = "{$this->directory}/{$directory}";
                }
            }
        }

        return $namespaces;
    }
}
