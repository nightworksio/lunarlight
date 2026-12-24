<?php

declare(strict_types=1);

// The formatting of the extension's PHP: its tests, their tools and its stubs in
// nightworksio/lunarlight.

return (new PhpCsFixer\Config())
    ->setCacheFile(__DIR__ . '/build/format.json')
    ->setRiskyAllowed(true)
    ->setFinder(
        PhpCsFixer\Finder::create()
            ->in([__DIR__, \dirname(__DIR__, 3) . '/packages/php/lunarlight'])
            ->exclude(['vendor', 'build']),
    )
    ->setRules([
        '@PER-CS' => true,
        'declare_strict_types' => true,
        'global_namespace_import' => ['import_classes' => true],
        'no_unused_imports' => true,
        'ordered_imports' => true,
        'phpdoc_align' => ['align' => 'left'],
        'phpdoc_trim' => true,
        // @PER-CS writes an empty body as `{}` on the line of its declaration, and SonarCloud's
        // php:S1808 holds the opening brace of a function or a class to a line of its own. With
        // this off, braces_position lays an empty body out as any other: the brace on the next
        // line, or after the `)` of a signature that spans lines.
        'single_line_empty_body' => false,
        'static_lambda' => true,
        'strict_comparison' => true,
        'strict_param' => true,
    ]);
