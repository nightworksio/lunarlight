// A GitLab project's container images, as its registry holds them: each image, the tags of one, and
// one tag read whole, with its digest and size.

import {
    ForgeError,
    Get,
    Listing,
    type Moment,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { get, numbered, segment } from '@nightworksio/lunarlight-forge/family/ask';
import { type Page } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    atAny,
    items,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

/** What an image holds. */
interface ImageFields {
    readonly id: number;
    readonly name: string;
    readonly path: string;
    readonly location: string;
    readonly tags: number | undefined;
    readonly created: Moment | undefined;
}

/** An image a project's container registry holds: the tags pushed under one name. */
export class Image {
    readonly #of: ImageFields;

    private constructor(of: ImageFields) {
        this.#of = of;
    }

    /** @internal */
    static of(of: ImageFields): Image {
        return new Image(of);
    }

    /** Its id, which {@link imageTags} names it by. */
    id(): number {
        return this.#of.id;
    }

    /** Its name below the project, empty for the image named as the project is. */
    name(): string {
        return this.#of.name;
    }

    /** Its full path in the registry: the project's, and its name. */
    path(): string {
        return this.#of.path;
    }

    /** Where it is pulled from: the registry's host, and its path. */
    location(): string {
        return this.#of.location;
    }

    /** How many tags it has, as GitLab counted them. */
    tags(): number | undefined {
        return this.#of.tags;
    }

    /** When it was first pushed, where GitLab says. */
    created(): Moment | undefined {
        return this.#of.created;
    }
}

/** What a tag of an image holds. */
interface TagFields {
    readonly name: string;
    readonly path: string;
    readonly location: string;
    readonly digest: string | undefined;
    readonly revision: string | undefined;
    readonly size: number | undefined;
    readonly created: Moment | undefined;
}

/**
 * A tag of an image: as GitLab lists it, its name and where it is pulled from, and read whole, the
 * manifest it names too.
 */
export class ImageTag {
    readonly #of: TagFields;

    private constructor(of: TagFields) {
        this.#of = of;
    }

    /** @internal */
    static of(of: TagFields): ImageTag {
        return new ImageTag(of);
    }

    /** Its name. */
    name(): string {
        return this.#of.name;
    }

    /** Its image's path and its name, parted by a `:`. */
    path(): string {
        return this.#of.path;
    }

    /** Where it is pulled from: the registry's host, and its path. */
    location(): string {
        return this.#of.location;
    }

    /** The digest of the manifest it names, which a pull by digest asks for, read whole alone. */
    digest(): string | undefined {
        return this.#of.digest;
    }

    /** The digest of its image's configuration, read whole alone. */
    revision(): string | undefined {
        return this.#of.revision;
    }

    /** How many bytes its layers hold, read whole alone. */
    size(): number | undefined {
        return this.#of.size;
    }

    /** When it was pushed, read whole alone. */
    created(): Moment | undefined {
        return this.#of.created;
    }
}

/** An image, as GitLab's registry API answers it. */
function image(found: Members): Image {
    const read = {
        id: number(found, 'id'),
        name: text(found, 'name'),
        path: text(found, 'path'),
        location: text(found, 'location'),
        tags: maybeNumber(found, 'tags_count'),
        created: maybeText(found, 'created_at'),
    };
    return Image.of({ ...read, created: atAny(read.created) });
}

/** A tag, as GitLab's registry API lists it, and answers it read whole. */
function tag(found: Members): ImageTag {
    const read = {
        name: text(found, 'name'),
        path: text(found, 'path'),
        location: text(found, 'location'),
        digest: maybeText(found, 'digest'),
        revision: maybeText(found, 'revision'),
        size: maybeNumber(found, 'total_size'),
        created: maybeText(found, 'created_at'),
    };
    return ImageTag.of({ ...read, created: atAny(read.created) });
}

/** What each item of one page of GitLab's is, read by `read`, and how many. */
function pageOf<T>(read: (found: Members) => T): (forge: unknown, body: string) => Page<T> {
    return (_, body) => {
        const listed = items(root(body));
        return [listed.map((node) => read(members(node))), listed.length];
    };
}

/**
 * How many of a registry's images or tags are asked to a page, where the forge keeps a project's
 * registry.
 *
 * @throws {ForgeError} `unsupported` where it is no GitLab project
 */
function registry(repository: Repository): string {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    return String(repository.api().readWithin().pageOn('gitlab'));
}

/**
 * The flow that lists the images of a GitLab project's container registry, each with how many tags
 * it has.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, whose container images are packages,
 *   which `Owner.packages` lists
 */
export function images(repository: Repository): Listing<Image> {
    const tail = `/registry/repositories?tags_count=true&per_page=${registry(repository)}`;
    return new Listing(repository.api(), repository.url() + tail, pageOf(image));
}

/**
 * The flow that lists the tags of the image `image` of a GitLab project's container registry, each
 * by its name and where it is pulled from, which {@link imageTag} reads whole.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, and `bad_name` where `image` is not a
 *   whole number of none or more
 */
export function imageTags(repository: Repository, image: number): Listing<ImageTag> {
    const size = registry(repository);
    const tail = `/registry/repositories/${numbered(image)}/tags?per_page=${size}`;
    return new Listing(repository.api(), repository.url() + tail, pageOf(tag));
}

/**
 * The flow that reads the tag `name` of the image `image` of a GitLab project's container registry
 * whole, with the digest of the manifest it names and how many bytes its layers hold: or nothing
 * where there is no such tag, image or project, or none the token is shown.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, and `bad_name` where `image` is not a
 *   whole number of none or more, or `name` is empty, `.` or `..`, or longer than is read
 */
export function imageTag(repository: Repository, image: number, name: string): Get<ImageTag> {
    registry(repository);
    const tail = `/registry/repositories/${numbered(image)}/tags/${segment(name)}`;
    return new Get(repository.forge(), get(repository, tail), (_, body) =>
        tag(members(root(body))),
    );
}
