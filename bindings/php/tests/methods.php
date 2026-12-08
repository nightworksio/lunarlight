<?php

declare(strict_types=1);

// What a class declares, as StubTest compares it: each public method but a constructor that
// takes nothing, which every class of an extension has, by whether it is static and by its
// parameters, in order, each marked `?` where it may be left out. A file of its own, because
// the stub is read by a PHP without the extension, which has no PHPUnit either.

return static function (ReflectionClass $class): array {
    $methods = [];
    foreach ($class->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        if ($method->name === '__construct' && $method->getNumberOfParameters() === 0) {
            continue;
        }
        $methods[$method->name] = [$method->isStatic(), array_map(
            static fn(ReflectionParameter $parameter): string => ($parameter->isOptional() ? '?' : '')
                . $parameter->name,
            $method->getParameters(),
        )];
    }

    return $methods;
};
