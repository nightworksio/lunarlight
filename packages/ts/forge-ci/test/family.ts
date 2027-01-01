// The family of calls this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: the calls of CI, commits and compares.

import type { Family } from '../../forge/test/families.ts';

/**
 * The calls of CI, commits and compares: the calls this package answers, and the words its
 * vectors' names hold.
 */
export const ci: Family = {
    name: 'ci',
    words: [
        '-runs-',
        '-run-',
        '-jobs-',
        '-job-',
        '-tasks-',
        '-check-suites-',
        '-statuses-',
        '-pipeline-checks-',
        '-required-',
        '-checks-',
        '-verified-',
        '-compare-',
        '-changed-files-',
        '-rerun',
        '-set-status-',
        '-check-run-',
        '-check-runs-',
    ],
    calls: [
        'runs',
        'tasks',
        'run',
        'jobs',
        'job',
        'check_suites',
        'statuses',
        'check_runs',
        'pipeline_checks',
        'checks_relisted',
        'verified',
        'required',
        'compare',
        'changed_files',
        'rerun',
        'rerun_failed',
        'rerun_job',
        'set_status',
        'create_check_run',
        'update_check_run',
    ],
    done: true,
};
