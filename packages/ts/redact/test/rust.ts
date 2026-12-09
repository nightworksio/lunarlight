import { tables } from '../../tools/files.ts';

/** The constants of the Rust crate, by their names, as its own test writes them. */
export const rust: Readonly<Record<string, unknown>> = tables('redact');

/** What a line may be made of to slow a rule down, without seams. */
export function parts(): string[] {
    return (rust['PARTS'] as string[]).map((part) => part.replaceAll('<>', ''));
}
