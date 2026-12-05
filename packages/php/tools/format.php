<?php

declare(strict_types=1);

// The formatting of every PHP package.

return (new PhpCsFixer\Config())
    ->setCacheFile(__DIR__ . '/build/format.json')
    ->setRiskyAllowed(true)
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
