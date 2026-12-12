<?php

declare(strict_types=1);

// What a class declares, as StubTest compares it: the class it extends, the interfaces it
// implements, an enum's cases by their values, the names of its public properties, which the
// stub declares readonly and the extension serves by getters, and each public method by its
// name, but a constructor that takes nothing, which every class of an extension has: whether it
// is static, and its parameters, in order, each marked `?` where it may be left out and `#`
// where it is a `SensitiveParameter`, which no trace shows. A file of its own, because the stub
// is read by a PHP without the extension, which has no PHPUnit either.

return static function (ReflectionClass $class): array {
    $methods = [];
    foreach ($class->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        if ($method->name === '__construct' && $method->getNumberOfParameters() === 0) {
            continue;
        }
        $methods[$method->name] = [$method->isStatic(), array_map(
            static fn(ReflectionParameter $parameter): string => ($parameter->isOptional() ? '?' : '')
                . ($parameter->getAttributes(SensitiveParameter::class) === [] ? '' : '#')
                . $parameter->name,
            $method->getParameters(),
        )];
    }
    ksort($methods);
    $interfaces = $class->getInterfaceNames();
    sort($interfaces);
    $enum = $class->name;
    $cases = is_a($enum, UnitEnum::class, true)
        ? array_map(
            static fn(ReflectionEnumUnitCase $case): string => $case instanceof ReflectionEnumBackedCase
                ? "{$case->name} = {$case->getBackingValue()}"
                : $case->name,
            (new ReflectionEnum($enum))->getCases(),
        )
        : null;
    $properties = array_map(
        static fn(ReflectionProperty $property): string => $property->name,
        array_filter(
            $class->getProperties(ReflectionProperty::IS_PUBLIC),
            static fn(ReflectionProperty $property): bool => !$property->isStatic(),
        ),
    );
    sort($properties);

    return [
        'extends' => $class->getParentClass() === false ? null : $class->getParentClass()->name,
        'implements' => $interfaces,
        'cases' => $cases,
        'properties' => $properties,
        'methods' => $methods,
    ];
};
