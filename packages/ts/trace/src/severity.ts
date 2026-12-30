// How severe what a log record says is, as OpenTelemetry's six ranges name it.

import { upper } from '@nightworksio/lunarlight-shared';

/** How severe what a record says is, by the name it has in every language. */
export type Severity = 'trace' | 'debug' | 'info' | 'warn' | 'error' | 'fatal';

/** Every severity, from the least to the most. */
export const SEVERITIES: readonly Severity[] = Object.freeze([
    'trace',
    'debug',
    'info',
    'warn',
    'error',
    'fatal',
]);

/** The number OTLP writes `severity` as: the first of its range. */
export function severityNumber(severity: Severity): number {
    return 4 * SEVERITIES.indexOf(severity) + 1;
}

/** The word OpenTelemetry writes as the text of `severity`: `TRACE`, `DEBUG` and the rest. */
export function severityText(severity: Severity): string {
    return upper(severity);
}
