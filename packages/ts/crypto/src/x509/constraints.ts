// The names an authority lets the certificates below it bear: its name constraints (RFC 5280,
// section 4.2.1.10), and a certificate's names held to them, as the Rust crate's
// `x509::NameConstraints` holds them.

import {
    type Bytes,
    hostNameFault,
    isHostName,
    lossy,
    lower,
    same,
    sameAscii,
    textOf,
} from '@nightworksio/lunarlight-shared';

import { Reader, SEQUENCE, UTF8_STRING, explicit, implicit, whole } from '../der.ts';
import type { Attribute, Certificate, Name } from '../x509.ts';
import { type ChainReason, X509Error } from './errors.ts';
import { type AlternativeName, MOST_NAMES, directory } from './names.ts';

/** The type of an electronic mail address in a subject, which a constraint on mailboxes holds too. */
const EMAIL_ADDRESS = '1.2.840.113549.1.9.1';

/**
 * The type of the `otherName` a mailbox whose local part goes beyond ASCII is written as,
 * `id-on-SmtpUTF8Mailbox` (RFC 9598, section 3).
 */
const SMTP_UTF8_MAILBOX = '1.3.6.1.5.5.7.8.9';

/** Why a certificate's names are refused, by the names a chain is refused by. */
type Refused = Extract<ChainReason, 'uncompared_name' | 'outside_constraints'>;

/** Whether a subtree is one names have to be within, or have to be outside. */
type Side = 'permitted' | 'excluded';

/** One subtree of names, by its kind; `uncompared` where its kind is not one that is compared. */
type Subtree =
    | { readonly kind: 'email' | 'dns' | 'uri'; readonly base: string }
    | { readonly kind: 'address'; readonly base: Bytes; readonly mask: Bytes }
    | { readonly kind: 'directory'; readonly base: Name }
    | { readonly kind: 'other' | 'x400' | 'edi_party' | 'registered' };

/**
 * What names an authority lets the certificates below it bear: the subtrees it permits, and those
 * it excludes.
 *
 * A name is held to the subtrees of its own kind alone, and a kind an authority says nothing of is
 * not constrained. Where it permits a kind, a name of that kind has to be within one of the
 * subtrees, and where it excludes one, within none of them, permitted or not. The names held are
 * the subject, where it is not empty, each electronic mail address in it, and every alternative
 * name:
 *
 * - a name in DNS is within `example.org` where it is that name or has labels before it, and within
 *   `.example.org` where it has at least one. A wildcard is excluded where any host it stands for
 *   is;
 * - a mailbox is within `ann@example.org` where it is that mailbox, within `example.org` where it
 *   is on that host, and within `.example.org` where it is on a host below it. A mailbox whose
 *   local part goes beyond ASCII is written as another kind, an `otherName`, and is held to the
 *   same subtrees by its host (RFC 9598, section 6), so it is no way past one, and within none of
 *   one mailbox, whose local part is ASCII;
 * - a URI is within `example.org` where its host is that one, and within `.example.org` where it is
 *   below it;
 * - an address is within a network of its own family, a base and a mask;
 * - a name of attributes is within another it starts with, relative name by relative name. Text is
 *   compared whatever its string type, the case of ASCII and the count of spaces; an excluded name
 *   whose text is not read here is taken as met, so that a rare string type is no way past it. So is
 *   one that differs where either holds a character beyond ASCII, whose case and spelling are not
 *   compared here: `école` is no way past `École`.
 *
 * The case of a host's name is no difference, and an empty constraint in DNS, on mailboxes or on
 * URIs holds every name of its kind. A constraint on a kind that is not compared here refuses every
 * name of that kind, as RFC 5280 asks of a reader that does not process one, and so does a name of a
 * constrained kind that cannot be compared. A common name is no host's name (RFC 9525, section 2),
 * so a constraint in DNS does not hold it.
 */
export class NameConstraints {
    readonly #permitted: readonly Subtree[];
    readonly #excluded: readonly Subtree[];

    private constructor(permitted: readonly Subtree[], excluded: readonly Subtree[]) {
        this.#permitted = permitted;
        this.#excluded = excluded;
    }

    /**
     * The constraints `value` writes: the DER a name constraints extension holds. It throws the
     * {@link X509Error} `unreadable_constraints` where it is not a `SEQUENCE` of permitted
     * subtrees, excluded ones or both, each list of one to {@link MOST_NAMES}; where a base is not
     * a name of its kind, a network of a mask with a gap among them; or where a subtree writes a
     * minimum or a maximum, which RFC 5280 has none write.
     */
    static read(value: Bytes): NameConstraints {
        // A value that is no `SEQUENCE` is read as one of neither list, which is refused.
        const lists = new Reader(whole(value, SEQUENCE));
        const first = lists.optional(explicit(0));
        const second = lists.optional(explicit(1));
        const permitted = first === undefined ? [] : subtrees(first);
        const excluded = second === undefined ? [] : subtrees(second);
        if (
            (first ?? second) === undefined ||
            permitted === undefined ||
            excluded === undefined ||
            !lists.empty()
        ) {
            throw new X509Error('unreadable_constraints');
        }
        return new NameConstraints(permitted, excluded);
    }

    /**
     * Why a certificate of the subject `subject` and the alternative names `names` bears a name
     * these do not let it, or nothing where it bears none: the first refusal, the subject asked
     * first, then each mail address in it, then each alternative name in its order.
     * `uncompared_name` is a name of a constrained kind that cannot be compared, and
     * `outside_constraints` one outside every permitted subtree or within an excluded one.
     */
    refusal(subject: Name, names: readonly AlternativeName[]): Refused | undefined {
        const subjects: AlternativeName[] = subject.isEmpty()
            ? []
            : [{ kind: 'directory', name: subject }];
        const mails = subject
            .attributes()
            .filter((attribute) => attribute.oid() === EMAIL_ADDRESS)
            // One that is no text is written `undefined`, which is no mailbox either.
            .map((attribute) => ({ kind: 'email', text: String(attribute.text()) }) as const);
        for (const name of [...subjects, ...mails, ...names]) {
            const refused = this.#refused(name);
            if (refused !== undefined) {
                return refused;
            }
        }
        return undefined;
    }

    /** Why these do not let a certificate bear `name`, or nothing where they do. */
    #refused(name: AlternativeName): Refused | undefined {
        const permitted = within(this.#permitted, name, 'permitted');
        const excluded = within(this.#excluded, name, 'excluded');
        if (permitted === 'uncompared' || excluded === 'uncompared') {
            return 'uncompared_name';
        }
        return permitted === false || excluded === true ? 'outside_constraints' : undefined;
    }
}

/**
 * Why a certificate of `chain`, the key's own first, bears a name the authorities above it, `root`
 * the last of them, may not vouch for, or nothing where none does. Each authority's constraints are
 * asked, the lowest first, of every certificate below it, the key's own first. A certificate issued
 * under its own name is passed over unless it is the key's own.
 */
export function constrained(
    chain: readonly Certificate[],
    root: Certificate,
): ChainReason | undefined {
    for (const [last, authority] of [...chain.slice(1), root].entries()) {
        let constraints: NameConstraints | undefined;
        try {
            constraints = authority.nameConstraints();
        } catch {
            return 'unreadable_constraints';
        }
        if (constraints === undefined) {
            continue;
        }
        const held = chain.filter(
            (certificate, at) =>
                at <= last && (at === 0 || !certificate.issuer().is(certificate.subject())),
        );
        for (const certificate of held) {
            let names: AlternativeName[];
            try {
                names = certificate.alternativeNames();
            } catch {
                return 'uncompared_name';
            }
            const refused = constraints.refusal(certificate.subject(), names);
            if (refused !== undefined) {
                return refused;
            }
        }
    }
    return undefined;
}

/**
 * Whether `name` is within one of the `held` that are asked of it, nothing where none is, and
 * `uncompared` where one of them cannot be compared with it.
 */
function within(
    held: readonly Subtree[],
    name: AlternativeName,
    side: Side,
): boolean | 'uncompared' | undefined {
    const met = held
        .filter((subtree) => isAsked(subtree, name))
        .map((subtree) => metBy(subtree, name, side));
    if (met.includes(undefined)) {
        return 'uncompared';
    }
    return met.length === 0 ? undefined : met.includes(true);
}

/**
 * The subtrees `written`, the content of a `GeneralSubtrees`, lists: at least one, and at most
 * {@link MOST_NAMES}.
 */
function subtrees(written: Bytes): Subtree[] | undefined {
    const list = new Reader(written);
    const read: Subtree[] = [];
    while (!list.empty()) {
        // An element that is no `SEQUENCE` is read as nothing, which holds no base.
        const subtree = new Reader(list.element(SEQUENCE));
        const element = subtree.any();
        const base = element === undefined ? undefined : based(element.tag, element.content);
        // A minimum of zero is the default, which DER leaves out, and RFC 5280 has nobody write
        // another or a maximum.
        if (base === undefined || !subtree.empty() || read.length === MOST_NAMES) {
            return undefined;
        }
        read.push(base);
    }
    return read.length === 0 ? undefined : read;
}

/** The subtree whose base is the `GeneralName` of the tag `tag` around `content`. */
function based(tag: number, content: Bytes): Subtree | undefined {
    switch (tag) {
        case explicit(0):
            return { kind: 'other' };
        case implicit(1):
            return worded('email', content, (text) => onHosts(text) || mailbox(text) !== undefined);
        case implicit(2):
            return worded('dns', content, onHosts);
        case explicit(3):
            return { kind: 'x400' };
        case explicit(4): {
            const base = directory(content);
            return base === undefined ? undefined : { kind: 'directory', base };
        }
        case explicit(5):
            return { kind: 'edi_party' };
        case implicit(6):
            return worded('uri', content, onHosts);
        case implicit(7):
            return network(content);
        case implicit(8):
            return { kind: 'registered' };
        default:
            return undefined;
    }
}

/** The subtree of the kind `kind` whose base is written in `IA5String`, empty or one `held` takes. */
function worded(
    kind: 'email' | 'dns' | 'uri',
    content: Bytes,
    held: (text: string) => boolean,
): Subtree | undefined {
    // A byte past ASCII reads as a character no host's name and no mailbox holds.
    const base = lossy(content);
    return base === '' || held(base) ? { kind, base } : undefined;
}

/**
 * The network `octets` writes, an address and then a mask as long, whose bits are ones and then
 * zeros.
 */
function network(octets: Bytes): Subtree | undefined {
    const length = octets.length / 2;
    if (length !== 4 && length !== 16) {
        return undefined;
    }
    const [base, mask] = [octets.slice(0, length), octets.slice(length)];
    const bits = Array.from(mask, (byte) => byte.toString(2).padStart(8, '0')).join('');
    return bits.includes('01') ? undefined : { kind: 'address', base, mask };
}

/**
 * Whether `subtree` is asked of `name`: one of its own kind, and a mailbox in either of the two kinds
 * one is written as.
 */
function isAsked(subtree: Subtree, name: AlternativeName): boolean {
    return (
        subtree.kind === name.kind ||
        (subtree.kind === 'email' && name.kind === 'other' && name.oid === SMTP_UTF8_MAILBOX)
    );
}

/**
 * Whether `name` is within `subtree`, for the side `side` of the constraints, or nothing where the
 * two are not compared.
 */
function metBy(subtree: Subtree, name: AlternativeName, side: Side): boolean | undefined {
    if (subtree.kind === 'dns' && name.kind === 'dns') {
        return metByHost(subtree.base, name.text, side);
    }
    if (subtree.kind === 'email' && name.kind === 'email') {
        return metByMailbox(subtree.base, mailbox(name.text));
    }
    if (subtree.kind === 'email' && name.kind === 'other') {
        return metByMailbox(subtree.base, mailboxBeyond(name.value));
    }
    if (subtree.kind === 'uri' && name.kind === 'uri') {
        const host = hostOf(name.text);
        return host === undefined ? undefined : on(subtree.base, host);
    }
    if (subtree.kind === 'address' && name.kind === 'address') {
        const { base, mask } = subtree;
        const { octets } = name;
        return (
            octets.length === base.length &&
            mask.every((bits, at) => (Number(octets[at]) & bits) === (Number(base[at]) & bits))
        );
    }
    if (subtree.kind === 'directory' && name.kind === 'directory') {
        return starts(subtree.base, name.name, side);
    }
    return undefined;
}

/** As {@link metBy}, for the name of a host. */
function metByHost(base: string, text: string, side: Side): boolean | undefined {
    if (hostNameFault(text, { wildcard: true }) !== undefined) {
        return undefined;
    }
    return (
        base === '' ||
        sameAscii(base, text) ||
        below(base, text) ||
        (side === 'excluded' && reaches(base, text))
    );
}

/** A local part and a host. */
type Mailbox = readonly [local: string, host: string];

/** As {@link metBy}, for the mailbox `held`, or nothing where it is not read as one. */
function metByMailbox(base: string, held: Mailbox | undefined): boolean | undefined {
    if (held === undefined) {
        return undefined;
    }
    const [local, host] = held;
    const only = mailbox(base);
    return only === undefined ? on(base, host) : only[0] === local && sameAscii(only[1], host);
}

/** Whether `base` is a host's name, after one dot or none. */
function onHosts(base: string): boolean {
    return isHostName(withoutDot(base));
}

/** `base` without the dot it may start with. */
function withoutDot(base: string): string {
    return base.replace(/^\./, '');
}

/**
 * Whether the host `host` is `base`, is below it where it starts with a dot, or is any host at all
 * where it is empty.
 */
function on(base: string, host: string): boolean {
    return base === '' || sameAscii(base, host) || (base.startsWith('.') && below(base, host));
}

/** Whether `name` has at least one label before `base`, which may start with the dot that ends them. */
function below(base: string, name: string): boolean {
    return lower(name).endsWith(`.${lower(withoutDot(base))}`);
}

/**
 * Whether the wildcard `name` stands for a host that is `base`: `*` is one label, so for the one
 * name of as many labels.
 */
function reaches(base: string, name: string): boolean {
    // A base of one label has no parent, and its last letter is none of a wildcard.
    return name.startsWith('*.') && sameAscii(name.slice(1), base.slice(base.indexOf('.')));
}

/** The local part and the host of the mailbox `text`, both in ASCII, as {@link parted} reads them. */
function mailbox(text: string): Mailbox | undefined {
    return BEYOND_ASCII.test(text) ? undefined : parted(text);
}

/**
 * The local part and the host of the mailbox beyond ASCII that `value`, the DER of an `otherName`'s
 * value, writes. One whose local part is ASCII is to be written as the other kind, so what a reader
 * takes it for is a guess.
 */
function mailboxBeyond(value: Bytes): Mailbox | undefined {
    const written = whole(value, UTF8_STRING);
    const text = written === undefined ? undefined : textOf(written);
    // A host is in ASCII, so what goes beyond it is the local part.
    return text !== undefined && BEYOND_ASCII.test(text) ? parted(text) : undefined;
}

/**
 * The local part and the host of the mailbox `text`, where it is written without quotes or
 * comments: one that has them is another spelling of a mailbox, which would be compared as a
 * different one. The host is in ASCII, each label beyond it as its A-label.
 */
function parted(text: string): Mailbox | undefined {
    const found = /^([!-~\u0080-\uffff]+)@([^@]+)$/.exec(text);
    const [local, host] = [found?.[1], found?.[2]];
    return local === undefined ||
        host === undefined ||
        /["\\@()<>[\],;:]/.test(local) ||
        !isHostName(host)
        ? undefined
        : [local, host];
}

/**
 * The host of the URI `uri`, where it has an authority whose host is a name: RFC 5280 has a
 * constrained URI of any other refused. An authority two readers may take two hosts from, with a
 * backslash or a second `@`, has none.
 */
function hostOf(uri: string): string | undefined {
    const authority = /^[A-Za-z\d+\-.]+:\/\/([^/?#]*)/.exec(uri)?.[1];
    if (authority === undefined || authority.includes('\\')) {
        return undefined;
    }
    const parts = authority.split('@');
    const host = parts.at(-1)?.replace(/:\d*$/, '');
    return host !== undefined && parts.length <= 2 && isHostName(host) ? host : undefined;
}

/** Whether the name `name` starts with the relative names of `base`. */
function starts(base: Name, name: Name, side: Side): boolean {
    const others = name.relative();
    return base.relative().every((one, at) => {
        const other = others[at];
        return other !== undefined && alike(one, other, side) && alike(other, one, side);
    });
}

/**
 * Whether each attribute of `asked` is among `held`: a relative name is a set, in which two
 * attributes differing in case alone may stand in either order.
 */
function alike(asked: readonly Attribute[], held: readonly Attribute[], side: Side): boolean {
    return asked.every((attribute) => held.some((found) => equal(attribute, found, side)));
}

/**
 * Whether two attributes are of one type and value. Where the text of either is not read, and they
 * are not the same bytes, or the two differ and not both are ASCII, an excluded one is taken as met
 * and a permitted one as not.
 */
function equal(one: Attribute, other: Attribute, side: Side): boolean {
    if (one.oid() !== other.oid()) {
        return false;
    }
    const [text, against] = [one.text(), other.text()];
    if (text === undefined || against === undefined) {
        return (
            side === 'excluded' || (one.tag() === other.tag() && same(one.value(), other.value()))
        );
    }
    const doubted = BEYOND_ASCII.test(`${text}${against}`);
    return words(text) === words(against) || (side === 'excluded' && doubted);
}

/** A character whose case and spelling are not compared. */
const BEYOND_ASCII = /[\u0080-\uffff]/;

/**
 * `text` with ASCII in lower case and its spaces before, after and between words counted for one,
 * as names are compared by.
 */
function words(text: string): string {
    const words = text.split(/[ \t\n\f\r]/).filter((word) => word !== '');
    return lower(words.join(' '));
}
