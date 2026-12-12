<?php

declare(strict_types=1);

// The formatting of the extension's PHP: its tests, their tools and its stub.

return (new PhpCsFixer\Config())
    ->setCacheFile(__DIR__ . '/build/format.json')
    ->setRiskyAllowed(true)
    ->setFinder(
        PhpCsFixer\Finder::create()
            ->in(__DIR__)
            ->exclude(['vendor', 'build'])
            ->append([\dirname(__DIR__) . '/lunarlight.stub.php']),
    )
    ->setRules([
        '@PER-CS' => true,
        'declare_strict_types' => true,
        'global_namespace_import' => ['import_classes' => true],
        'no_unused_imports' => true,
        'ordered_imports' => true,
        'phpdoc_align' => ['align' => 'left'],
        'phpdoc_trim' => true,
        'static_lambda' => true,
        'strict_comparison' => true,
        'strict_param' => true,
    ]);
