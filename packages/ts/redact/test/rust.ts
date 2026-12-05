import { source } from '../../tools/files.ts';

const LITERAL =
    /r#"(.*?)"#|r"(.*?)"|"((?:[^"\\]|\\.)*)"|\b(RANDOM|None|block::NAME|block::PATTERN)\b/gs;

/** What the constant `name` of the Rust crate is written as. */
function written(path: string, name: string): string {
    const text = source(`crates/lunarlight-redact/src/${path}`);
    const [, value] = new RegExp(`const ${name}: [^=]*=(.*?);\\n(?!   )`, 's').exec(text) ?? [];
    if (value === undefined) {
        throw new Error(`${path} has no ${name}`);
    }
    return value.replace(/^ *\/\/.*$/gm, '');
}

/** The texts in the constant `name`, and the names of what else is in it. */
export function texts(path: string, name: string): string[] {
    return Array.from(
        written(path, name).matchAll(LITERAL),
        ([, hashed, raw, plain, other]) =>
            hashed ?? raw ?? other ?? (JSON.parse(`"${plain ?? ''}"`) as string),
    );
}

/** The number the constant `name` is, which may be a product. */
export function number(path: string, name: string): number {
    return written(path, name)
        .split('*')
        .reduce((product, factor) => product * Number(factor), 1);
}

/** What a line may be made of to slow a rule down, without seams. */
export function parts(): string[] {
    return texts('testing.rs', 'PARTS').map((part) => part.replaceAll('<>', ''));
}
