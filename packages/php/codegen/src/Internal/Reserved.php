<?php

declare(strict_types=1);

namespace Lunarlight\Codegen\Internal;

/**
 * The words each language keeps for itself, each list written out from the source it cites, as
 * the Rust crate writes them. `vectors/codegen/reserved/` holds each whole.
 *
 * @internal
 */
final class Reserved
{
    /**
     * Rust's keywords, from the Rust Reference's "Keywords" for edition 2024: the strict keywords
     * and the reserved ones, which no name may be but as a raw identifier. The weak keywords
     * (`union`, `raw`, `safe`, `macro_rules`) are names like any other. `_` is added, which the
     * Reference's "Identifiers" says is no identifier.
     */
    public const array RUST = [
        'Self', '_', 'abstract', 'as', 'async', 'await', 'become', 'box', 'break', 'const', 'continue',
        'crate', 'do', 'dyn', 'else', 'enum', 'extern', 'false', 'final', 'fn', 'for', 'gen', 'if', 'impl',
        'in', 'let', 'loop', 'macro', 'match', 'mod', 'move', 'mut', 'override', 'priv', 'pub', 'ref',
        'return', 'self', 'static', 'struct', 'super', 'trait', 'true', 'try', 'type', 'typeof', 'unsafe',
        'unsized', 'use', 'virtual', 'where', 'while', 'yield',
    ];

    /** The keywords a raw identifier cannot be, from the Rust Reference's "Identifiers", and `_`. */
    public const array RUST_NOT_RAW = ['Self', '_', 'crate', 'self', 'super'];

    /** ECMAScript 2025's `ReservedWord` (section 12.7.2), which no binding may be. */
    public const array ECMASCRIPT = [
        'await', 'break', 'case', 'catch', 'class', 'const', 'continue', 'debugger', 'default', 'delete',
        'do', 'else', 'enum', 'export', 'extends', 'false', 'finally', 'for', 'function', 'if', 'import',
        'in', 'instanceof', 'new', 'null', 'return', 'super', 'switch', 'this', 'throw', 'true', 'try',
        'typeof', 'var', 'void', 'while', 'with', 'yield',
    ];

    /**
     * What strict mode code, which every module is, adds to them: the words section 12.7.2 keeps
     * from it, and `arguments` and `eval`, which section 13.1.1 keeps from a binding there.
     */
    public const array ECMASCRIPT_STRICT = [
        'arguments', 'eval', 'implements', 'interface', 'let', 'package', 'private', 'protected', 'public',
        'static',
    ];

    /**
     * The names TypeScript's checker refuses a class, an interface, an enum or a type alias (its
     * diagnostics 2414, 2427, 2431 and 2457): the predefined types.
     */
    public const array TYPESCRIPT_TYPES = [
        'any', 'bigint', 'boolean', 'never', 'number', 'object', 'string', 'symbol', 'undefined', 'unknown',
    ];

    /**
     * The property names ECMAScript gives a meaning of their own: `__proto__` in an object literal
     * sets its prototype (Annex B.3.1), and a class field called `constructor` or a static one
     * called `prototype` is a syntax error (section 15.7.1).
     */
    public const array ECMASCRIPT_MEMBERS = ['__proto__', 'constructor', 'prototype'];

    /**
     * PHP's keywords and compile-time constants, from the PHP Manual's "List of Keywords", which
     * none of a class, a function or a constant may be. PHP reads them in any case.
     */
    public const array PHP = [
        '__CLASS__', '__DIR__', '__FILE__', '__FUNCTION__', '__LINE__', '__METHOD__', '__NAMESPACE__',
        '__PROPERTY__', '__TRAIT__', '__halt_compiler', 'abstract', 'and', 'array', 'as', 'break',
        'callable', 'case', 'catch', 'class', 'clone', 'const', 'continue', 'declare', 'default', 'die',
        'do', 'echo', 'else', 'elseif', 'empty', 'enddeclare', 'endfor', 'endforeach', 'endif',
        'endswitch', 'endwhile', 'eval', 'exit', 'extends', 'final', 'finally', 'fn', 'for', 'foreach',
        'function', 'global', 'goto', 'if', 'implements', 'include', 'include_once', 'instanceof',
        'insteadof', 'interface', 'isset', 'list', 'match', 'namespace', 'new', 'or', 'print', 'private',
        'protected', 'public', 'readonly', 'require', 'require_once', 'return', 'static', 'switch',
        'throw', 'trait', 'try', 'unset', 'use', 'var', 'while', 'xor', 'yield',
    ];

    /**
     * The names the PHP Manual's "Other reserved words" keeps from a class, an interface, a trait
     * or an enum, the two it reserves softly (`resource`, `numeric`) among them, with `enum`,
     * `self` and `parent`, which PHP refuses there too.
     */
    public const array PHP_TYPES = [
        'bool', 'enum', 'false', 'float', 'int', 'iterable', 'mixed', 'never', 'null', 'numeric', 'object',
        'parent', 'resource', 'self', 'string', 'true', 'void',
    ];

    /** The one name a PHP variable or parameter cannot have. */
    public const array PHP_VARIABLES = ['this'];

    /** The one name a PHP class constant or enum case cannot have, since `Name::class` is the class's name. */
    public const array PHP_MEMBERS = ['class'];

    /**
     * Python's keywords, as `keyword.kwlist` lists them in Python 3.13, which no name may be, an
     * attribute's among them, and `__debug__`, which nothing may be assigned to. The soft keywords
     * (`match`, `case`, `type`, `_`) are names like any other.
     */
    public const array PYTHON = [
        'False', 'None', 'True', '__debug__', 'and', 'as', 'assert', 'async', 'await', 'break', 'class',
        'continue', 'def', 'del', 'elif', 'else', 'except', 'finally', 'for', 'from', 'global', 'if',
        'import', 'in', 'is', 'lambda', 'nonlocal', 'not', 'or', 'pass', 'raise', 'return', 'try', 'while',
        'with', 'yield',
    ];
}
