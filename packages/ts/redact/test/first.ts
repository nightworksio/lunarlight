import { Redactor } from '@nightworksio/lunarlight-redact';
import { Secret } from '@nightworksio/lunarlight-secret';

const password = Secret.named('DATABASE_PASSWORD', 'hunter2');
const redactor = new Redactor({ known: [password], namedKnown: true });

/** A line as it may be written to a log. */
export function cleaned(line: string): string {
    // 'login failed for hunter2' is 'login failed for [REDACTED:DATABASE_PASSWORD]'
    return redactor.text(line);
}
