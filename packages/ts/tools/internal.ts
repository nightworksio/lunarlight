// No package calls what another marks `@internal`, and no package's declarations name what it marks
// so itself.
//
// A package is published with `stripInternal`: what a comment before it marks `@internal` is left
// out of its declarations, so it is no API of anybody's. The packages are checked and tested
// against each other's source, through the paths of tsconfig.json, so the compiler would never say
// that one calls what the other leaves out: each builds against the other's declarations alone,
// and only there would the call fail. So the sources are read here with the compiler, and each
// name one package's source reaches is found where it is declared: in another package, it may not
// be marked. A constructor is reached by `new` and by `super`, and by a class that extends one of
// another package's and writes none of its own.
//
// What a package's own declarations name has to stay in them too: a type a public declaration is
// written with, a class it extends and a name an entry exports again may not be marked, or what is
// published names what is not there; nor may a member that a type it extends or implements asks
// for. A member that is private, a body and a value are not written
// into the declarations, and a declaration marked itself is left out whole.
//
// What a family of another package needs is given to it by name, as forge gives its families the
// `./family/…` entries, and is not marked.
import { join, relative, sep } from 'node:path';

import ts from 'typescript';

import { byUnits } from '../shared/src/index.ts';

/** The packages' directory, which every path is read from. */
export const here: string = join(import.meta.dirname, '..');

/** The package of `file`, where it is a package's source. */
function packageOf(file: string): string | undefined {
    const [component, place] = relative(here, file).split(sep);
    return place === 'src' ? component : undefined;
}

/** Whether a comment before `node` says `@internal`, as `stripInternal` reads it. */
function marked(node: ts.Node): boolean {
    const text = node.getSourceFile().text;
    return (ts.getLeadingCommentRanges(text, node.pos) ?? []).some(({ pos, end }) =>
        text.slice(pos, end).includes('@internal'),
    );
}

/** Whether `node` is left out of the declarations: a variable is by its statement's comment. */
function internal(node: ts.Node): boolean {
    return (
        marked(node) ||
        (ts.isVariableDeclaration(node) &&
            ts.isVariableDeclarationList(node.parent) &&
            marked(node.parent.parent))
    );
}

/** Whether `node` is a member no declaration holds: a private one, by its keyword or its `#`. */
function isPrivate(node: ts.Node): boolean {
    const modifiers = ts.canHaveModifiers(node) ? (ts.getModifiers(node) ?? []) : [];
    const name = ts.getNameOfDeclaration(node as ts.Declaration);
    return (
        modifiers.some((modifier) => modifier.kind === ts.SyntaxKind.PrivateKeyword) ||
        (name !== undefined && ts.isPrivateIdentifier(name))
    );
}

/**
 * Whether the type named at `node` is written into the declarations and kept there: it is no part
 * of a body, a value or a private member, nothing around it is marked, and the statement it is in
 * is exported.
 */
function emitted(node: ts.Node): boolean {
    let top: ts.Node = node;
    for (let at: ts.Node = node; !ts.isSourceFile(at); at = at.parent) {
        const valued =
            (ts.isVariableDeclaration(at) || ts.isPropertyDeclaration(at) || ts.isParameter(at)) &&
            at.initializer !== undefined &&
            within(node, at.initializer);
        if (internal(at) || isPrivate(at) || ts.isBlock(at) || valued) {
            return false;
        }
        top = at;
    }
    const modifiers = ts.canHaveModifiers(top) ? (ts.getModifiers(top) ?? []) : [];
    return modifiers.some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword);
}

/** Whether `node` is `outer` or inside it. */
function within(node: ts.Node, outer: ts.Node): boolean {
    return node.pos >= outer.pos && node.end <= outer.end;
}

/**
 * Each member of `declaration` that is left out of its declarations where a type it extends or
 * implements asks for one of its name, with that name and the type: where it is left out, the class
 * published no longer holds to its type.
 */
function required(
    declaration: ts.ClassDeclaration | ts.InterfaceDeclaration,
    checker: ts.TypeChecker,
): [ts.Node, string, string][] {
    const bases = (declaration.heritageClauses ?? [])
        .flatMap((clause) => clause.types)
        .map((base) => checker.getTypeAtLocation(base));
    const found: [ts.Node, string, string][] = [];
    for (const member of declaration.members) {
        const name = member.name;
        if (name === undefined || ts.isPrivateIdentifier(name) || !internal(member)) {
            continue;
        }
        for (const base of bases) {
            const asked = base.getProperty(name.getText());
            const kept = (asked?.declarations ?? []).some((one) => !internal(one));
            if (asked !== undefined && kept && (asked.flags & ts.SymbolFlags.Optional) === 0) {
                found.push([member, name.getText(), checker.typeToString(base)]);
            }
        }
    }
    return found;
}

/** Every package's source, read with the options of tsconfig.json, and the checker of its names. */
export function sources(): [readonly ts.SourceFile[], ts.TypeChecker] {
    const read = ts.readConfigFile(join(here, 'tsconfig.json'), (path) => ts.sys.readFile(path));
    const parsed = ts.parseJsonConfigFileContent(read.config, ts.sys, here);
    const files = parsed.fileNames.filter((file) => packageOf(file) !== undefined);
    const program = ts.createProgram(files, { ...parsed.options, noEmit: true });
    const own = program
        .getSourceFiles()
        .filter((file) => !file.isDeclarationFile && packageOf(file.fileName) !== undefined);
    return [own, program.getTypeChecker()];
}

/** What `node` names a type by, where it is a node that does. */
function namedBy(node: ts.Node): ts.EntityName | ts.Expression | undefined {
    if (ts.isTypeReferenceNode(node)) {
        return node.typeName;
    }
    if (ts.isExpressionWithTypeArguments(node)) {
        return node.expression;
    }
    return ts.isTypeQueryNode(node) ? node.exprName : undefined;
}

/** What each of `sources` reaches that is left out where it is declared, as `path:line what`. */
export function reached(files: readonly ts.SourceFile[], checker: ts.TypeChecker): string[] {
    const found: string[] = [];
    const resolved = (node: ts.Node): readonly ts.Declaration[] => {
        const symbol = checker.getSymbolAtLocation(node);
        const target =
            symbol !== undefined && symbol.flags & ts.SymbolFlags.Alias
                ? checker.getAliasedSymbol(symbol)
                : symbol;
        return target?.declarations ?? [];
    };
    for (const file of files) {
        const own = packageOf(file.fileName);
        const say = (node: ts.Node, what: string, declaration: ts.Node): void => {
            const line = file.getLineAndCharacterOfPosition(node.getStart()).line + 1;
            const there = declaration.getSourceFile();
            const at = there.getLineAndCharacterOfPosition(declaration.getStart()).line + 1;
            found.push(
                `${relative(here, file.fileName)}:${line} ${what}, marked at ` +
                    `${relative(here, there.fileName)}:${at}`,
            );
        };
        /** Whether `declaration` is another package's, and left out of its declarations. */
        const others = (declaration: ts.Node): boolean => {
            const other = packageOf(declaration.getSourceFile().fileName);
            return other !== undefined && other !== own && internal(declaration);
        };
        /** Whether `declaration` is this package's, and left out of its declarations. */
        const ours = (declaration: ts.Node): boolean =>
            packageOf(declaration.getSourceFile().fileName) === own && internal(declaration);
        /** A name of another package's. */
        const calls = (node: ts.Node): void => {
            if (ts.isIdentifier(node) || ts.isPrivateIdentifier(node)) {
                for (const declaration of resolved(node).filter(others)) {
                    say(node, `calls ${node.text}`, declaration);
                }
            }
        };
        /** A constructor of another package's, called by `new` or by `super`. */
        const makes = (node: ts.Node): void => {
            if (
                ts.isNewExpression(node) ||
                (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.SuperKeyword)
            ) {
                const declaration = checker.getResolvedSignature(node)?.declaration;
                if (declaration !== undefined && others(declaration)) {
                    say(node, `makes ${node.expression.getText()}`, declaration);
                }
            }
        };
        /** A constructor of another package's that a class with none of its own takes over. */
        const takesOver = (node: ts.Node): void => {
            if (!ts.isClassDeclaration(node) || node.members.some(ts.isConstructorDeclaration)) {
                return;
            }
            const bases = (node.heritageClauses ?? [])
                .filter((clause) => clause.token === ts.SyntaxKind.ExtendsKeyword)
                .flatMap((clause) => clause.types);
            for (const base of bases) {
                const made = resolved(base.expression)
                    .filter((declaration) => ts.isClassDeclaration(declaration))
                    .flatMap((declaration) =>
                        declaration.members.filter(ts.isConstructorDeclaration),
                    );
                for (const declaration of made.filter(others)) {
                    say(node, `extends ${base.expression.getText()}`, declaration);
                }
            }
        };
        /** A type of this package's that a declaration it hands out names. */
        const declares = (node: ts.Node): void => {
            const named = namedBy(node);
            if (named !== undefined && emitted(node)) {
                const name = ts.isQualifiedName(named) ? named.right : named;
                for (const declaration of resolved(name).filter(ours)) {
                    say(node, `declares with ${named.getText()}`, declaration);
                }
            }
        };
        /** A member that a class or an interface is asked for, left out of its declaration. */
        const leavesOut = (node: ts.Node): void => {
            if (
                (ts.isClassDeclaration(node) || ts.isInterfaceDeclaration(node)) &&
                !internal(node)
            ) {
                for (const [member, name, base] of required(node, checker)) {
                    say(member, `leaves out ${name}, which ${base} asks for`, member);
                }
            }
        };
        /** What an entry of this package's exports, left out of its declarations. */
        const exported = (node: ts.Node): void => {
            if (ts.isExportSpecifier(node) && !internal(node.parent.parent)) {
                for (const declaration of resolved(node.name).filter(ours)) {
                    say(node, `exports ${node.name.text}`, declaration);
                }
            }
        };
        const visit = (node: ts.Node): void => {
            calls(node);
            makes(node);
            takesOver(node);
            declares(node);
            leavesOut(node);
            exported(node);
            ts.forEachChild(node, visit);
        };
        visit(file);
    }
    return found.sort(byUnits);
}
