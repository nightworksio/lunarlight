// The vectors of `vectors/crawl/`, each with the kind of case its directories say it is, which its
// answer reads as `kind`: `robots`, or `sitemap/read` and `sitemap/write`, two directories deep.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('crawl'), (path) => (path.startsWith('sitemap/') ? 2 : 1));
}
