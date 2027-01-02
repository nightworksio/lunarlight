<?php

declare(strict_types=1);

// Run before PHPUnit where the sanitizer looks for what is never let go of (sanitized.sh): as PHP
// ends, it lets go of what the static properties of PHPUnit's classes keep and collects it. PHP
// empties those after the last time it looks for objects that keep each other, and PHPUnit's do, so
// they would be told of as the extension's leaks are, by PHP's own functions alone. What is told of
// after this, an object of the application's among it, something of the extension's did not let go
// of.

register_shutdown_function(static function (): void {
    foreach (get_declared_classes() as $class) {
        if (preg_match('/^(PHPUnit|SebastianBergmann)\\\\/', $class) !== 1) {
            continue;
        }
        foreach ((new ReflectionClass($class))->getProperties(ReflectionProperty::IS_STATIC) as $property) {
            foreach ([null, []] as $empty) {
                try {
                    $property->setValue(null, $empty);
                    break;
                } catch (TypeError) {
                    // A property of another type: it is tried as a list, and is left where it is none.
                }
            }
        }
    }
    gc_collect_cycles();
});
