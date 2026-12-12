<?php

declare(strict_types=1);

// Fails where a line of PHP is longer than 120 characters, and names each one. php-cs-fixer
// leaves the length of a line alone, and SonarCloud fails a line over 120 (its rule php:S103),
// so the length is held here, before a push reaches it. A directory is read whole, but for
// what Composer, the tools and Cargo put there.
//
//   php width.php <file or directory>...

const MOST = 120;

const NOT_OURS = ['vendor', 'build', 'target'];

$long = [];
foreach (array_slice($argv, 1) as $path) {
    $files = is_dir($path)
        ? new RecursiveIteratorIterator(new RecursiveCallbackFilterIterator(
            new RecursiveDirectoryIterator($path, FilesystemIterator::SKIP_DOTS),
            static fn(SplFileInfo $file): bool => !$file->isDir() || !in_array($file->getFilename(), NOT_OURS, true),
        ))
        : [new SplFileInfo($path)];
    foreach ($files as $file) {
        if (!$file instanceof SplFileInfo || $file->getExtension() !== 'php') {
            continue;
        }
        $lines = file($file->getPathname(), FILE_IGNORE_NEW_LINES);
        if ($lines === false) {
            $long[] = "{$file->getPathname()}: cannot be read";
            continue;
        }
        foreach ($lines as $at => $line) {
            if (mb_strlen($line, 'UTF-8') > MOST) {
                $long[] = "{$file->getPathname()}:" . ($at + 1);
            }
        }
    }
}
if ($long !== []) {
    fwrite(STDERR, 'longer than ' . MOST . " characters:\n  " . implode("\n  ", $long) . "\n");
    exit(1);
}
