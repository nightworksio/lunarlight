// Whether a statement adds up to the balances it states. The check corrects nothing: it states the
// difference and leaves both balances and every entry as the file wrote them.

import type { Check, Statement } from '../statement.ts';
import { money } from './money.ts';
import { moved } from './model.ts';

/** Whether the opening balance and what every entry moved the account by give the closing one. */
export function check(statement: Statement): Check {
    const { opening, closing } = statement;
    if (opening === null) {
        return { unchecked: 'no_opening' };
    }
    if (closing === null) {
        return { unchecked: 'no_closing' };
    }
    const { currency } = opening.amount;
    const closed = { minor: -closing.amount.minor, currency: closing.amount.currency };
    let net = 0n;
    for (const amount of [...statement.entries.map(moved), closed, opening.amount]) {
        if (amount.currency !== currency) {
            return { unchecked: 'currencies' };
        }
        // Each is exact, and their sum may not be, so it is summed as a whole number.
        net += BigInt(amount.minor);
    }
    const difference = -net;
    const fits =
        difference >= -BigInt(Number.MAX_SAFE_INTEGER) &&
        difference <= BigInt(Number.MAX_SAFE_INTEGER);
    const held = fits ? money(Number(difference), currency) : undefined;
    if (held === undefined) {
        return { unchecked: 'out_of_range' };
    }
    return held.minor === 0 ? 'balanced' : { unbalanced: { difference: held } };
}
