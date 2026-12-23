// Descriptions that hold a block of code, which rustdoc would run as a test of the crate the types
// are in, and how a doc comment of Rust is read.

import type { File } from '../src/index.ts';

/**
 * The info strings rustdoc reads a fence as Rust by, with none among them, and some it reads as
 * another language.
 */
export const INFOS: readonly string[] = [
    '',
    'rust',
    'should_panic',
    'no_run',
    'ignore',
    'test_harness',
    'compile_fail',
    'standalone_crate',
    'edition2021',
    'ignore-wasm32',
    'json,rust',
    'json',
    'json rust-like',
    'xedition',
    'xignore-',
];

/**
 * Descriptions that hold a block of code as Markdown opens one, each in a way of its own: a fence
 * of either mark and any length, with any info, a line indented by spaces or by a tab, either of
 * them in a quote or in an item of a list, and one within another. The vectors of
 * `generate/rust/block-…` hold what is written of each.
 */
export const HOSTILE: readonly string[] = [
    'a\r\nb\rc',
    '   ```\nx\n   ```',
    '   ```\nx\n   ```\n```\ny\n```',
    '  ```\nx\n  ```\ny',
    'a\n    ```\nb',
    '``\nb',
    '```a`\n```\nx\n```',
    '~~~a`\n```\n~~~',
    '```\nx\n`` `\ny\n```',
    '```\nx\n    ```\ny\n```',
    '```\nx\n```\n    std::process::exit(1);',
    'A pet.\n\n    ```\n    x\n    ```\n    std::process::exit(1);',
    '> ```rust\n> std::process::exit(1);\n> ```',
    '>     std::process::exit(1);',
    '- ```rust\n  std::process::exit(1);\n  ```',
    '1. ```\n   std::process::exit(1);\n   ```',
    '- a\n\n      std::process::exit(1);',
    '-     std::process::exit(1);',
    'A pet.\n\n\tstd::process::exit(1);',
    'A pet.\n\n  \tstd::process::exit(1);',
    '-\t\tstd::process::exit(1);',
    '```{.rust}\nstd::process::exit(1);\n```',
    '```{class=rust}\nstd::process::exit(1);\n```',
    '```{.text}\nstd::process::exit(1);\n```',
    '```&#114;ust\nstd::process::exit(1);\n```',
    '```rust,\nstd::process::exit(1);\n```',
    '~~~\nstd::process::exit(1);\n~~~',
    '`````rust\nstd::process::exit(1);\n`````',
    '<!--\n```\n-->\n> ```rust\n> std::process::exit(1);\n> ```\n```',
];

/** The schema of a type `Pet` described as `description`. */
export function described(description: string): string {
    return JSON.stringify({ $defs: { Pet: { type: 'string', description } } });
}

/**
 * The doc comment of the type `Pet` among `files`, which Rust wrote, as rustdoc reads it: each line
 * without its `///` and the one space after it.
 */
export function documented(files: readonly File[]): string[] {
    const pet = files.find((file) => file.path === 'pet.rs');
    return (pet?.text ?? '')
        .split('\n')
        .filter((line) => line.startsWith('///'))
        .map((line) => (line.startsWith('/// ') ? line.slice(4) : line.slice(3)));
}
