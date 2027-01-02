<?php

declare(strict_types=1);

// What a class declares, as StubTest compares it: the class it extends, the interfaces it
// implements, an enum's cases by their values, the names of its public properties, which the
// stub declares readonly and the extension serves by getters, and each public method by its
// name, but a constructor that takes nothing, which every class of an extension has: whether it
// is static, and its parameters, in order, each marked `?` where it may be left out, `#` where it
// is a `SensitiveParameter`, which no trace shows, `...` where it takes every argument left and
// `&` where it is taken by reference. Beside those: whether it is final, its constants by their
// values, the type of an enum's values, and the types its methods take and answer, each a list of
// the types of a union, which a stub may say more narrowly than the extension, whose handler
// checks what its declared type lets through. A stub's default is read too, so that one that
// names nothing fails: it is written for the analysis, and nothing else evaluates it. A file of
// its own, because the stub is read by a PHP without the extension, which has no PHPUnit either.

return static function (ReflectionClass $class): array {
    $typed = static function (?ReflectionType $type) use ($class): array {
        $said = $type instanceof ReflectionUnionType ? $type->getTypes() : array_filter([$type]);
        $named = [];
        foreach ($said as $one) {
            $named[] = $one instanceof ReflectionNamedType && $one->getName() === 'self'
                ? $class->name
                : ltrim((string) $one, '?');
            if (!$type instanceof ReflectionUnionType && $one->allowsNull() && (string) $one !== 'mixed') {
                $named[] = 'null';
            }
        }

        return $named;
    };
    $types = [];
    $constants = [];
    foreach ($class->getReflectionConstants() as $constant) {
        if (!$constant->isEnumCase()) {
            $constants[$constant->name] = [$constant->isPublic(), $constant->getValue()];
        }
    }
    ksort($constants);
    $methods = [];
    foreach ($class->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        if ($method->name === '__construct' && $method->getNumberOfParameters() === 0) {
            continue;
        }
        $types[$method->name]['answers'] = $typed($method->getReturnType());
        foreach ($method->getParameters() as $parameter) {
            $types[$method->name]['$' . $parameter->name] = $typed($parameter->getType());
            if (!$class->isInternal() && $parameter->isDefaultValueAvailable()) {
                $parameter->getDefaultValue();
            }
        }
        $methods[$method->name] = [$method->isStatic(), array_map(
            static fn(ReflectionParameter $parameter): string => ($parameter->isOptional() ? '?' : '')
                . ($parameter->getAttributes(SensitiveParameter::class) === [] ? '' : '#')
                . ($parameter->isVariadic() ? '...' : '')
                . ($parameter->isPassedByReference() ? '&' : '')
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
        // PHP lets nobody extend an enum, and says it is final of one written in PHP alone.
        'final' => $class->isFinal() || $class->isEnum(),
        'constants' => $constants,
        'backed' => $cases === null ? null : (string) (new ReflectionEnum($enum))->getBackingType(),
        'cases' => $cases,
        'properties' => $properties,
        'methods' => $methods,
        'types' => $types,
    ];
};
