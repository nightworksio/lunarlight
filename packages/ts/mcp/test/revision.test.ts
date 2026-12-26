import { expect, test } from 'vitest';

import {
    ASSUMED,
    GREETED,
    JULY_2026,
    JUNE_2025,
    LATEST,
    MARCH_2025,
    NOVEMBER_2025,
    REVISIONS,
    batches,
    negotiate,
    revisionNamed,
    stateless,
} from '../src/index.ts';

test('each revision is named by its date and read back', () => {
    expect(REVISIONS).toEqual(['2025-03-26', '2025-06-18', '2025-11-25', '2026-07-28']);
    expect([MARCH_2025, JUNE_2025, NOVEMBER_2025, JULY_2026]).toEqual(REVISIONS);
    for (const revision of REVISIONS) {
        expect(revisionNamed(revision)).toBe(revision);
    }
    expect(revisionNamed('2024-11-05')).toBeUndefined();
    expect(revisionNamed(' 2025-06-18')).toBeUndefined();
    expect(revisionNamed('')).toBeUndefined();
});

test('a revision of a session is kept and any other answered with the newest of them', () => {
    expect(negotiate('2025-03-26')).toBe('2025-03-26');
    expect(negotiate('2025-06-18')).toBe('2025-06-18');
    expect(negotiate('2025-11-25')).toBe('2025-11-25');
    expect(negotiate('2024-11-05')).toBe('2025-11-25');
    expect(negotiate('2026-07-28')).toBe('2025-11-25');
    expect(negotiate('2099-01-01')).toBe(GREETED);
    expect(GREETED).toBe('2025-11-25');
    expect(LATEST).toBe('2026-07-28');
    expect(ASSUMED).toBe('2025-03-26');
});

test('the revisions are ordered and only the oldest takes a batch', () => {
    expect(MARCH_2025 < JUNE_2025).toBe(true);
    expect(JUNE_2025 < NOVEMBER_2025).toBe(true);
    expect(REVISIONS.map(batches)).toEqual([true, false, false, false]);
    expect(NOVEMBER_2025 < JULY_2026).toBe(true);
    expect(REVISIONS.map(stateless)).toEqual([false, false, false, true]);
});
