/** The seconds since 1970 that `text` names, or nothing where it is no date. */
export declare function httpDate(text: string): number | undefined;
/**
 * The seconds since 1970 that `text` names as an RFC 5322 date, as mail and RSS write it, read
 * leniently, or nothing where it is no date.
 *
 * The day of the week may be left out, and where it is written it has to be one, in any case,
 * followed by a comma, but it is not held against the date: a writer gets the day wrong more often
 * than the date, and the date is what is meant.
 */
export declare function mailDate(text: string): number | undefined;
