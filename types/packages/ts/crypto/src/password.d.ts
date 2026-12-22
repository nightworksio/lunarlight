import { type Random } from '../../bytes/src/index.ts';
import { HoldsSecret, Secret } from '../../secret/src/index.ts';
/**
 * The bytes of salt a hash is made with: what the PHC string format calls the recommended length,
 * and the length bcrypt takes and no other.
 */
export declare const SALT_LENGTH = 16;
/** The most bytes of a password bcrypt reads. */
export declare const MOST_BCRYPT_BYTES = 72;
/**
 * The iterations a Qt hash is made and read at where the caller names no other count: the count a
 * Qt program checks with.
 */
export declare const QT_ITERATIONS = 100000;
/** The most bytes of a written hash that are read. Every form within the limits is far shorter. */
export declare const MOST_WRITTEN_BYTES = 256;
/** The fewest bytes of salt an Argon2id or a Qt hash is read or made with, as Argon2 takes. */
export declare const FEWEST_SALT_BYTES = 8;
/** The most bytes of salt an Argon2id or a Qt hash is read or made with. */
export declare const MOST_SALT_BYTES = 64;
/** The fewest bytes of an Argon2id hash that are read: fewer are guessed by their collisions. */
export declare const FEWEST_HASH_BYTES = 16;
/** The most bytes of an Argon2id hash that are read. */
export declare const MOST_HASH_BYTES = 64;
/** Argon2id, version 19. */
export interface Argon2id {
    readonly name: 'argon2id';
    /** The memory each hash takes, in KiB, at least eight for each lane. */
    readonly memory: number;
    /** The passes over that memory, at least one. */
    readonly passes: number;
    /** The lanes the memory is split into, at least one. */
    readonly lanes: number;
}
/** bcrypt. */
export interface Bcrypt {
    readonly name: 'bcrypt';
    /** The cost, 4 to 31: the function runs 2^cost rounds. */
    readonly cost: number;
}
/** PBKDF2-HMAC-SHA512 in Qt's form. */
export interface QtPbkdf2Sha512 {
    readonly name: 'qt-pbkdf2-sha512';
    /** The iterations, at least one. */
    readonly iterations: number;
}
/** How a password is hashed, and what each hash costs, by the name the Rust crate gives it. */
export type Hashing = Argon2id | Bcrypt | QtPbkdf2Sha512;
/** Argon2id at OWASP's parameters: 19 MiB of memory, two passes and one lane. */
export declare const ARGON2ID: Argon2id;
/** bcrypt at cost 10, the cost PHP and most programs that write bcrypt make it at. */
export declare const BCRYPT: Bcrypt;
/** Qt's PBKDF2-SHA512 at the 100,000 iterations a Qt program checks it with. */
export declare const QT_PBKDF2_SHA512: QtPbkdf2Sha512;
/**
 * The least work of an Argon2id hash that is made, its memory in KiB times its passes: OWASP's
 * lowest setting, 7 MiB (7,168 KiB) and five passes, and each of the others it lists, more memory
 * for fewer passes.
 */
export declare const FLOOR_ARGON2_WORK = 35840;
/** The least cost of a bcrypt hash that is made, the one OWASP gives and most programs make it at. */
export declare const FLOOR_BCRYPT_COST = 10;
/** The fewest iterations of a Qt hash that is made, a tenth of the `QT_ITERATIONS` it checks with. */
export declare const FLOOR_QT_ITERATIONS = 10000;
/**
 * How a hash is made: a {@link Hashing}, held to the floor of cost unless {@link belowFloor} says
 * otherwise. A `Hashing` given where a `Making` is taken is held to the floor.
 */
export interface Making {
    /** How the hash is made. */
    readonly hashing: Hashing;
    /** Whether it is refused where it costs less than the floor. */
    readonly floored: boolean;
}
/**
 * `hashing`, made even where it costs less than the floor ({@link FLOOR_ARGON2_WORK},
 * {@link FLOOR_BCRYPT_COST} and {@link FLOOR_QT_ITERATIONS}). It is for a test, which makes hashes
 * by the hundred, and for a program that writes hashes another system checks at a lower cost it
 * cannot change. A hash made so is as cheap to guess against as its cost says.
 */
export declare function belowFloor(hashing: Hashing): Making;
/**
 * Whether a hash made as `hashing` says costs at least the floor. A hash that is read is not held
 * to the floor, so that a password set long ago still checks; a caller that asks this of
 * {@link PasswordHash.hashing} after the password checks knows to make the hash again.
 */
export declare function meetsFloor(hashing: Hashing): boolean;
/**
 * The bounds a hash is read within, as in Rust: Argon2id of at most 256 MiB, 32 passes and 16
 * lanes, and bcrypt of at most cost 16. A hash that is read was written by someone else, and
 * checking a password against it costs what it says: these bounds keep that cost the caller's.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export declare class Limits {
    #private;
    /**
     * Argon2id of at most `memory` KiB, `passes` passes and `lanes` lanes, and bcrypt of at most
     * `cost`.
     *
     * @throws {RangeError} where one is not a whole number, or is negative
     */
    constructor(memory?: number, passes?: number, lanes?: number, cost?: number);
    /**
     * The same limits, with Argon2id's memory at most `memory` KiB.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    memory(memory: number): Limits;
    /**
     * The same limits, with Argon2id's passes at most `passes`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    passes(passes: number): Limits;
    /**
     * The same limits, with Argon2id's lanes at most `lanes`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lanes(lanes: number): Limits;
    /**
     * The same limits, with bcrypt's cost at most `cost`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    cost(cost: number): Limits;
    /** The most memory of an Argon2id hash that is read, in KiB. */
    mostMemory(): number;
    /** The most passes of an Argon2id hash that is read. */
    mostPasses(): number;
    /** The most lanes of an Argon2id hash that is read. */
    mostLanes(): number;
    /** The highest cost of a bcrypt hash that is read. */
    mostCost(): number;
}
/** Why a hash is not read or made, by the name a vector expects. */
export type PasswordReason = 'malformed' | 'unsupported' | 'too_costly' | 'invalid' | 'below_floor' | 'too_long' | 'nul_byte' | 'unsalted';
/**
 * A hash that is not read or made, and why. It names what is wrong and never the password or the
 * hash. A value that is wrong, so a `TypeError`.
 */
export declare class PasswordError extends TypeError {
    readonly name = "PasswordError";
    /** Why, by the name a vector expects. */
    readonly kind: PasswordReason;
    /** Refused for `kind`, where `cause` is what the host threw, if it threw. */
    constructor(kind: PasswordReason, options?: ErrorOptions);
}
/**
 * A password's hash, with the salt and the parameters it was made with.
 *
 * Its string, its JSON and what Node's inspector prints are a redaction; the hash leaves it only
 * through {@link PasswordHash.written}, as a `Secret`.
 */
export declare class PasswordHash extends HoldsSecret {
    #private;
    private constructor();
    /**
     * The hash `text` writes, in any of the three forms, held to `limits`, with a Qt hash read at
     * `qtIterations`, for a program that checks it with another count than {@link QT_ITERATIONS}:
     * the form names none.
     *
     * @throws {PasswordError} `malformed` where the text is none of the forms or is longer than
     *   {@link MOST_WRITTEN_BYTES}, `unsupported` where it is a form of another variant or
     *   version, `invalid` where no hash is made with its parameters, salt or hash, and
     *   `too_costly` where it costs more than the limits allow. They are asked in that order.
     */
    static read(text: string, limits?: Limits, qtIterations?: number): PasswordHash;
    /**
     * `password` hashed as `making` says, salted with {@link SALT_LENGTH} bytes drawn from
     * `random`, the host's own where none is given: a {@link Hashing}, held to the floor of cost,
     * or one made with {@link belowFloor}.
     *
     * @throws {PasswordError} `unsalted` where `random` has no bytes for the salt, and otherwise as
     *   {@link PasswordHash.salted}.
     */
    static make(making: Hashing | Making, password: Secret, random?: Random): Promise<PasswordHash>;
    /**
     * `password` hashed as `making` says with the `salt` given: the same hash every time, for a
     * caller that keeps its own source of salt, and for a test.
     *
     * @throws {PasswordError} For bcrypt, `too_long` where the password is longer than the 72 bytes
     *   it reads, and `nul_byte` where it holds a NUL. `invalid` where no hash is made with the
     *   parameters or with a salt of this length: bcrypt takes 16 bytes, and the others 8 to 64.
     *   `below_floor` where the hash would cost less than the floor and `making` holds it there.
     *   They are asked in that order. For a Qt hash, `too_costly` where the host's Web Crypto
     *   refuses its iterations.
     */
    static salted(making: Hashing | Making, password: Secret, salt: Uint8Array): Promise<PasswordHash>;
    /** How it was made. */
    hashing(): Hashing;
    /** The hash in its form, as the program that reads it reads it: whoever holds it can guess. */
    written(): Secret;
    /**
     * Whether `password` is the one this was made of, the hash compared in time that says nothing
     * of where it differs. A bcrypt hash is checked on the first 72 bytes of the password, as every
     * implementation checks it, and a password holding a NUL does not check against one, since
     * bcrypt would have stopped reading it there.
     *
     * @throws {PasswordError} `too_costly` where the host's Web Crypto refuses a Qt hash's
     *   iterations, as Cloudflare Workers does above a cap of its own.
     */
    verifies(password: Secret): Promise<boolean>;
    /**
     * Whether `other` was made the same way, with the same salt and the same hash, which is
     * compared in time that says nothing of where it differs.
     */
    sameAs(other: PasswordHash): boolean;
}
