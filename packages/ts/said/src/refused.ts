/**
 * The refusals every reader of a text gives, and the one of whatever makes something of random
 * bytes. Each is said here once, so it is put into each language one way, whichever package
 * refused.
 */

export {
    refusedFileTooLarge as fileTooLarge,
    refusedFileTooLong as fileTooLong,
    refusedHostUnrandom as hostUnrandom,
    refusedNotUtf8 as notUtf8,
    refusedTextTooLong as textTooLong,
    refusedTooDeep as tooDeep,
    refusedUnrandom as unrandom,
    unrandomBecause,
    unrandomThrown,
} from './messages.ts';
