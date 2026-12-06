// The statements of a CSV, one for each of the customer's accounts it names, in the order they first
// appear. A CSV states no balances, so none of them can be checked against itself.

import { type Building, type Open, statement } from '../model.ts';

export class Filed {
    readonly #statements: { readonly statement: Open; notBooked: number }[] = [];

    /** Files `entry` under the account `own`, or counts it as not booked where there is none. */
    file(own: string | undefined, entry: Building | undefined): void {
        const number = own ?? null;
        let filed = this.#statements.find(
            ({ statement }) => (statement.account?.number ?? null) === number,
        );
        if (filed === undefined) {
            const opened = statement();
            opened.account = own === undefined ? null : { number: own, currency: null };
            filed = { statement: opened, notBooked: 0 };
            this.#statements.push(filed);
        }
        if (entry === undefined) {
            filed.notBooked++;
        } else {
            filed.statement.entries.push(entry);
        }
    }

    finish(): Open[] {
        return this.#statements.map(({ statement, notBooked }) => {
            if (notBooked > 0) {
                statement.remarks.push({ not_booked: { count: notBooked } });
            }
            return statement;
        });
    }
}
