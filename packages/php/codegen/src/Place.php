<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

/**
 * What a name names, which decides the words it cannot be: a PHP class cannot be called `string`,
 * and a method can be called `list`; a TypeScript property can be called `class`, and a variable
 * cannot.
 */
enum Place: string
{
    /** A type: a struct, class, interface, trait, enum or type alias. */
    case Type = 'type';
    /** A function, or a constant outside a type. */
    case Function = 'function';
    /** A local variable or a parameter. */
    case Variable = 'variable';
    /**
     * What is reached through a value or a type: a field, a property, a method, an enum's case or
     * a type's constant.
     */
    case Member = 'member';
}
