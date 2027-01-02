/**
 * The sentences that join what a package said to why it was said, or to the place it is about.
 * Many packages say a refusal and then its reason, or a fault and then where it is, so each is said
 * here once and is put into each language one way, whichever package joined the two.
 */

export {
    joinedAtByte as atByte,
    joinedAtLine as atLine,
    joinedBecause as because,
    joinedBecauseWithheld as becauseWithheld,
    joinedBecauseWords as becauseWords,
} from './messages.ts';
