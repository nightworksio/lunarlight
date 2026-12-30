// What an error says is `said`, and what a service answered is `answered`, in every package: one
// name for each, so that a word means one thing across the TypeScript clients (SPEC §2.1.5).
//
// Every class under a package's `src/` that is named as an error is, `…Error`, is read with the
// TypeScript compiler, with each interface of its file that an error is made from: its `Context`
// and a `ServiceAnswer`. Of each, a property named `said` is a `Said`, what the error says in no
// language, and a property named `answered` is text, the words a service answered with, withheld
// as they were kept. Rust names those words `said()`; a TypeScript error's `said` is its own
// message, so the words have the other name here.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import ts from 'typescript';
import { expect, test } from 'vitest';

const here = join(import.meta.dirname, '..');

/** The interfaces of an error's file that hold what an error is made from. */
const MADE_FROM = ['Context', 'ServiceAnswer'];

/** The type a property named `said` has: what an error says, in no language. */
const SAID = 'Said';

/** The types a property named `answered` may have: the words a service answered with, or none. */
const ANSWERED = ['string', 'string | undefined'];

/** Whether `node` is a class named as an error is. */
function isError(node: ts.Node): node is ts.ClassDeclaration {
    return ts.isClassDeclaration(node) && (node.name?.text.endsWith('Error') ?? false);
}

/** Whether `node` is an interface an error of its file is made from. */
function isMadeFrom(node: ts.Node): node is ts.InterfaceDeclaration {
    return ts.isInterfaceDeclaration(node) && MADE_FROM.includes(node.name.text);
}

/**
 * What is wrong in the file at `path`, whose text is `text`: each property named `said` that is not
 * a `Said`, and each named `answered` that is not text, of an error or of what it is made from, as
 * `path: Holder.name: type`. A file that declares no error is not read for what it is made from.
 */
export function misnamed(path: string, text: string): string[] {
    const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
    const holders = file.statements.filter(isError);
    if (holders.length === 0) {
        return [];
    }
    const found: string[] = [];
    for (const holder of [...holders, ...file.statements.filter(isMadeFrom)]) {
        for (const member of holder.members) {
            const name =
                member.name !== undefined && ts.isIdentifier(member.name) ? member.name.text : '';
            const type =
                ts.isPropertyDeclaration(member) || ts.isPropertySignature(member)
                    ? (member.type?.getText(file) ?? '')
                    : undefined;
            const wrong =
                (name === 'said' && type !== undefined && type !== SAID) ||
                (name === 'answered' && type !== undefined && !ANSWERED.includes(type));
            if (wrong) {
                found.push(`${path}: ${holder.name?.text ?? ''}.${name}: ${type}`);
            }
        }
    }
    return found;
}

test("every error's said is what it says, and a service's words are answered", () => {
    const paths = globSync('*/src/**/*.ts', { cwd: here });
    expect(paths.length).toBeGreaterThan(100);
    const found = paths.flatMap((path) => misnamed(path, readFileSync(join(here, path), 'utf8')));
    expect(found).toEqual([]);
});

test('a said that is text, or answered words that are not, are found where an error holds them', () => {
    const text = `
        export interface Context { readonly said?: string; readonly status?: number }
        export interface ServiceAnswer { readonly answered?: Said }
        interface Fields { readonly said: string }
        export class AcmeError extends KindedError<Kind> {
            readonly answered: string | undefined;
            readonly said: string;
            said(): string { return ''; }
        }
        export class Gone extends Error { readonly said: string }
        export class OtherError extends Error { readonly said = 'written'; }
    `;
    expect(misnamed('a.ts', text)).toEqual([
        'a.ts: AcmeError.said: string',
        'a.ts: OtherError.said: ',
        'a.ts: Context.said: string',
        'a.ts: ServiceAnswer.answered: Said',
    ]);
});

test('what an error says and what a service answered pass, and a file with no error is not read', () => {
    const held = `
        export interface Context { readonly answered?: string }
        export class AcmeError extends Error {
            declare readonly said: Said;
            readonly answered: string | undefined;
            readonly [key: string]: unknown;
        }
    `;
    expect(misnamed('a.ts', held)).toEqual([]);
    expect(misnamed('b.ts', 'export interface Context { readonly said: string }')).toEqual([]);
});
