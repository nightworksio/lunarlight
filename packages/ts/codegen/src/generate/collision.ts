// Two names of a schema that a language writes alike, as the Rust crate says them.

/**
 * Two names a generator's language writes alike, so that the second has none of its own:
 * `pet-owner` and `petOwner` are both `PetOwner` as a type. Each is said as the schema writes it,
 * and a type written in place, which has no name there, by where it is: `Pet owner`.
 */
export interface Collision {
    /** The name both are written by. */
    readonly name: string;
    /** The type both are in, where they are two of its fields or of its values. */
    readonly within: string | undefined;
    /** The one that has the name, and none where the generator keeps it for a file of its own. */
    readonly first: string | undefined;
    /** The one that has none. */
    readonly second: string;
}

/**
 * Every name of a schema that a generator's language writes as it writes another, for which it
 * writes no file, unless it is asked to number them.
 */
export class Collided extends Error {
    readonly kind = 'collided';
    /** Each of them, in the order they are found: the model's own types, then what each holds. */
    readonly collisions: readonly Collision[];

    constructor(collisions: readonly Collision[]) {
        super(collisions.map(said).join('; '));
        this.name = 'Collided';
        this.collisions = collisions;
    }
}

function said({ name, within, first, second }: Collision): string {
    if (first === undefined) {
        return `\`${name}\`, which names \`${second}\`, is written to a file the generator keeps`;
    }
    const place = within === undefined ? '' : `in \`${within}\`, `;
    return `${place}\`${name}\` names both \`${first}\` and \`${second}\``;
}
