// The vectors of `vectors/mcp/`, each with the kind of case its directories say it is, which its
// answer reads as `kind`: `negotiate`, `session` and `refused`, and those of a transport two
// directories deep, as `stdio/read` and `http/judge` are.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('mcp'), (path) => (/^(?:stdio|http)\//.test(path) ? 2 : 1));
}
