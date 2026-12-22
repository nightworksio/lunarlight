import { existsSync } from 'node:fs';
import { join } from 'node:path';

/**
 * The directory of the repository: the one above the packages that holds the vectors. It is a
 * module of its own, so a tool that needs only the place, such as the build of a bundle, loads no
 * package's source and needs none of them built.
 */
export const repository: string = above(join(import.meta.dirname, '..'));

function above(directory: string): string {
    // Not a fixed number of steps up, because the mutants run in a copy that is further down.
    return existsSync(join(directory, 'vectors/README.md'))
        ? directory
        : above(join(directory, '..'));
}
