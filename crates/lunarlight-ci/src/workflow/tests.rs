use super::*;

fn read(text: &str) -> Workflow {
    Workflow::read(text, &Options::new()).unwrap()
}

fn refused(text: &str) -> (&'static str, usize) {
    let error = Workflow::read(text, &Options::new()).unwrap_err();
    (error.kind(), error.line())
}

const WORKFLOW: &str = "\
name: Build ${{ github.ref_name }}
on:
  push:
    branches: [main, 'release/**']
    tags: v*
  pull_request:
  schedule:
    - cron: '0 3 * * *'
    - cron: '30 4 * * 1'
  workflow_dispatch:
    inputs:
      level:
        type: string
permissions:
  contents: read
  id-token: write
jobs:
  build:
    name: Build
    if: ${{ github.event_name == 'push' }}
    permissions: read-all
    steps:
      - uses: actions/checkout@8e5e7e5ab8b370d6c329ec480221332ada57f0ab
      - id: test
        name: Test
        if: false
        run: cargo test
      - uses: ./.github/actions/setup
  release:
    needs: build
    uses: acme/ci/.github/workflows/release.yml@v1
  report:
    needs: [build, release]
    permissions: {}
    steps:
      - uses: ${{ matrix.action }}
";

#[test]
fn a_workflow_is_read_with_its_triggers_permissions_and_jobs() {
    let workflow = read(WORKFLOW);
    assert_eq!(workflow.name(), Some("Build ${{ github.ref_name }}"));
    let events: Vec<&str> = workflow.triggers().iter().map(Trigger::event).collect();
    assert_eq!(
        events,
        ["push", "pull_request", "schedule", "workflow_dispatch"]
    );
    let push = &workflow.triggers()[0];
    assert_eq!(
        push.filter("branches"),
        Some(["main".to_owned(), "release/**".to_owned()].as_slice())
    );
    assert_eq!(push.filter("tags"), Some(["v*".to_owned()].as_slice()));
    assert_eq!(push.filter("paths"), None);
    assert_eq!(workflow.triggers()[1].filters(), []);
    assert_eq!(
        workflow.triggers()[2].filter("cron"),
        Some(["0 3 * * *".to_owned(), "30 4 * * 1".to_owned()].as_slice())
    );
    assert_eq!(workflow.triggers()[3].filters(), []);
    let permissions = workflow.permissions().unwrap();
    assert_eq!(permissions.access("id-token"), Access::Write);
    assert_eq!(permissions.access("contents"), Access::Read);
    assert_eq!(permissions.access("issues"), Access::None);

    let [build, release, report] = workflow.jobs() else {
        panic!("three jobs");
    };
    assert_eq!(
        (build.id(), build.line(), build.name()),
        ("build", 18, Some("Build"))
    );
    assert_eq!(
        build.condition(),
        Some("${{ github.event_name == 'push' }}")
    );
    assert_eq!(build.permissions(), Some(&Permissions::ReadAll));
    assert_eq!(
        build.permissions().unwrap().access("anything"),
        Access::Read
    );
    assert_eq!(build.needs(), Vec::<String>::new());
    let [checkout, test, setup] = build.steps() else {
        panic!("three steps");
    };
    assert_eq!(checkout.line(), 23);
    assert!(checkout.uses().unwrap().pinned());
    assert_eq!(
        (test.id(), test.name(), test.condition(), test.run()),
        (
            Some("test"),
            Some("Test"),
            Some("false"),
            Some("cargo test")
        )
    );
    assert!(test.uses().is_none());
    assert_eq!(setup.uses().unwrap().uses().unwrap().form(), "local");
    assert_eq!(release.needs(), ["build"]);
    assert_eq!(release.steps(), []);
    let called = release.uses().unwrap();
    assert_eq!(
        (called.text(), called.line(), called.pinned()),
        ("acme/ci/.github/workflows/release.yml@v1", 31, false)
    );
    assert_eq!(report.needs(), ["build", "release"]);
    assert_eq!(report.permissions(), Some(&Permissions::Scopes(Vec::new())));
    assert_eq!(
        report.permissions().unwrap().access("contents"),
        Access::None
    );
}

#[test]
fn every_uses_is_found_in_order_with_its_line_and_what_it_names() {
    let workflow = read(WORKFLOW);
    let found: Vec<(&str, usize, bool)> = workflow
        .uses()
        .map(|used| (used.text(), used.line(), used.pinned()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "actions/checkout@8e5e7e5ab8b370d6c329ec480221332ada57f0ab",
                23,
                true
            ),
            ("./.github/actions/setup", 28, true),
            ("acme/ci/.github/workflows/release.yml@v1", 31, false),
            ("${{ matrix.action }}", 36, false),
        ]
    );
    let expression = workflow.uses().last().unwrap();
    assert_eq!(
        expression.uses().unwrap_err().reason(),
        UsesKind::Expression
    );
}

#[test]
fn on_is_an_event_a_list_of_them_or_nothing() {
    let one = read("on: push\n");
    assert_eq!(one.triggers()[0].event(), "push");
    let many = read("on: [push, pull_request]\n");
    assert_eq!(many.triggers().len(), 2);
    let none = read("jobs: {}\n");
    assert_eq!(none.triggers(), []);
    assert_eq!(none.jobs(), []);
    assert_eq!(none.name(), None);
    assert_eq!(none.permissions(), None);
    let all = read("permissions: write-all\n");
    assert_eq!(all.permissions().unwrap().access("contents"), Access::Write);
}

#[test]
fn anchors_are_the_values_they_name_and_expressions_stay_text() {
    let text = "\
on: push
jobs:
  a:
    steps:
      - &checkout
        uses: actions/checkout@v4
  b:
    steps:
      - *checkout
      - run: echo ${{ secrets.TOKEN }}
";
    let workflow = read(text);
    let lines: Vec<usize> = workflow.uses().map(Used::line).collect();
    assert_eq!(lines, [6, 6]);
    assert_eq!(
        workflow.jobs()[1].steps()[1].run(),
        Some("echo ${{ secrets.TOKEN }}")
    );
}

#[test]
fn a_scalar_a_runner_reads_as_text_is_read_as_text() {
    let workflow = read("on:\n  push:\n    branches: [1, true, x]\njobs:\n  a:\n    name: 7\n");
    assert_eq!(
        workflow.triggers()[0].filter("branches"),
        Some(["1".to_owned(), "true".to_owned(), "x".to_owned()].as_slice())
    );
    assert_eq!(workflow.jobs()[0].name(), Some("7"));
}

#[test]
fn a_number_is_read_as_the_text_the_runner_writes() {
    let workflow =
        read("name: 3.10\non:\n  push:\n    branches: [1.0, 1e15, 0.00001, .inf, -.inf, .nan]\n");
    assert_eq!(workflow.name(), Some("3.1"));
    let branches = workflow.triggers()[0].filter("branches").unwrap();
    assert_eq!(
        branches,
        ["1", "1E+15", "1E-05", "Infinity", "-Infinity", "NaN"]
    );
    let big = read("name: 12345678901234567\n");
    assert_eq!(big.name(), Some("1.23456789012346E+16"));
}

const INPUTS: &str = "\
env:
  CI: true
  LEVEL: 3.10
jobs:
  build:
    env: ${{ fromJSON(needs.setup.outputs.env) }}
    steps:
      - uses: actions/setup-node@v4
        with:
          node-version: 20
          cache:
          check-latest: false
          registry-url: 'https://npm.example'
        env:
          TOKEN: ${{ secrets.TOKEN }}
      - name: Test
        shell: bash
        working-directory: ./app
        run: |
          npm ci

          npm test
      - run: >
          echo one
          two
      - run: \"a\\nb\"
      - run: make
      - uses: ./x
";

#[test]
fn a_step_s_inputs_and_each_env_are_read_as_text() {
    let workflow = read(INPUTS);
    let env = workflow.env().unwrap();
    assert_eq!(env.line(), 2);
    assert_eq!(env.expression(), None);
    let entries: Vec<_> = env
        .entries()
        .iter()
        .map(|entry| (entry.name(), entry.value(), entry.line()))
        .collect();
    assert_eq!(entries, [("CI", "true", 2), ("LEVEL", "3.1", 3)]);

    let job = &workflow.jobs()[0];
    let env = job.env().unwrap();
    assert_eq!(
        (env.expression(), env.entries(), env.line()),
        (
            Some("${{ fromJSON(needs.setup.outputs.env) }}"),
            [].as_slice(),
            6
        )
    );

    let setup = &job.steps()[0];
    let with = setup.with().unwrap();
    assert_eq!(with.line(), 10);
    assert_eq!(with.get("node-version"), Some("20"));
    assert_eq!(with.get("cache"), Some(""));
    assert_eq!(with.get("check-latest"), Some("false"));
    assert_eq!(with.get("registry-url"), Some("https://npm.example"));
    assert_eq!(
        setup.env().unwrap().get("TOKEN"),
        Some("${{ secrets.TOKEN }}")
    );
    assert_eq!((setup.shell(), setup.working_directory()), (None, None));
    assert_eq!(setup.run_lines().count(), 0);

    let test = &job.steps()[1];
    assert_eq!((test.with(), test.env()), (None, None));
    assert_eq!(
        (test.shell(), test.working_directory()),
        (Some("bash"), Some("./app"))
    );
    let lines: Vec<_> = test.run_lines().collect();
    assert_eq!(lines, [(20, "npm ci"), (21, ""), (22, "npm test")]);
}

#[test]
fn a_run_not_written_as_a_literal_block_is_on_the_line_it_starts_on() {
    let workflow = read(INPUTS);
    let steps = workflow.jobs()[0].steps();
    let folded: Vec<_> = steps[2].run_lines().collect();
    assert_eq!(folded, [(23, "echo one two")]);
    let quoted: Vec<_> = steps[3].run_lines().collect();
    assert_eq!(quoted, [(26, "a"), (26, "b")]);
    let plain: Vec<_> = steps[4].run_lines().collect();
    assert_eq!(plain, [(27, "make")]);
}

#[test]
fn a_composite_step_s_inputs_are_read_as_a_job_s() {
    let text = "runs:\n  using: composite\n  steps:\n    - uses: a/b@v1\n      with:\n        x: 1.50\n    - run: |\n        make\n      shell: bash\n";
    let action = ActionFile::read(text, &Options::new()).unwrap();
    assert_eq!(action.steps()[0].with().unwrap().get("x"), Some("1.5"));
    let run = &action.steps()[1];
    assert_eq!(run.shell(), Some("bash"));
    assert_eq!(run.run_lines().collect::<Vec<_>>(), [(8, "make")]);
}

#[test]
fn what_is_not_in_a_runner_s_shape_is_refused_at_its_line() {
    for (text, line) in [
        ("- not a mapping\n", 1),
        ("jobs: []\n", 1),
        ("jobs:\n  a: 1\n", 2),
        ("jobs:\n  a:\n    steps: {}\n", 3),
        ("jobs:\n  a:\n    steps:\n      - run\n", 4),
        ("jobs:\n  a:\n    steps:\n      - uses: [a]\n", 4),
        ("jobs:\n  a:\n    steps:\n      - run: [a]\n", 4),
        ("jobs:\n  a:\n    steps:\n      - run: ~\n", 4),
        ("env: [a]\n", 1),
        ("env: a\n", 1),
        ("env:\n", 1),
        ("env:\n  A: [a]\n", 2),
        ("env:\n  A: {b: c}\n", 2),
        ("env:\n  A: 1\n  '': 2\n", 3),
        ("jobs:\n  a:\n    env: 3\n", 3),
        (
            "jobs:\n  a:\n    steps:\n      - with:\n          a: [b]\n",
            5,
        ),
        (
            "jobs:\n  a:\n    steps:\n      - run: a\n        shell: ''\n",
            5,
        ),
        (
            "jobs:\n  a:\n    steps:\n      - run: a\n        shell: [bash]\n",
            5,
        ),
        (
            "jobs:\n  a:\n    steps:\n      - working-directory: {}\n",
            4,
        ),
        ("jobs:\n  a:\n    needs: {b: c}\n", 3),
        ("permissions: read\n", 1),
        ("permissions:\n  contents: admin\n", 2),
        ("permissions:\n  contents: [read]\n", 2),
        ("on:\n  push: main\n", 2),
        ("on:\n  schedule:\n    - 0 3 * * *\n", 3),
        ("on:\n  schedule:\n    - at: 3\n", 3),
        ("on: {push: {branches: [{a: b}]}}\n", 1),
        ("name: [a]\n", 1),
    ] {
        assert_eq!(refused(text), ("shape", line), "{text}");
    }
}

#[test]
fn a_merge_key_is_the_key_it_is_written_as_whatever_the_options_say() {
    let text = "on: push\nenv: &env\n  <<: here\njobs:\n  build:\n    env: *env\n    steps:\n      - run: make\n";
    let refusing = Options::new().merge_keys(MergeKeys::Refused);
    for options in [Options::new(), refusing] {
        let workflow = Workflow::read(text, &options).unwrap();
        assert_eq!(workflow.jobs()[0].steps()[0].run(), Some("make"));
        let env = workflow.jobs()[0].env().unwrap();
        // An alias is where the anchor it names is.
        assert_eq!((env.get("<<"), env.line()), (Some("here"), 2));
        let action = ActionFile::read("runs:\n  using: node20\n  <<: x\n", &options).unwrap();
        assert_eq!(action.using(), Some("node20"));
    }
}

#[test]
fn what_yaml_refuses_is_refused_by_yaml_s_kind() {
    // A merge key is a key, as the runner reads it, and a key twice is
    // refused however it is written.
    assert_eq!(
        refused("on: push\nenv:\n  <<: a\n  '<<': b\n"),
        ("duplicate_key", 4)
    );
    assert_eq!(
        refused("on: push\non: pull_request\n"),
        ("duplicate_key", 2)
    );
    let options = Options::new().values(3);
    let error = Workflow::read("on: [a, b, c]\n", &options).unwrap_err();
    assert_eq!(error.kind(), "too_many");
    assert!(matches!(error.reason(), WorkflowKind::Yaml(_)));
    assert!(error.to_string().starts_with("line 1: "));
    let shape = Workflow::read("jobs: []\n", &Options::new()).unwrap_err();
    assert_eq!(
        shape.to_string(),
        "line 1: a value is not in the shape a runner reads a workflow in"
    );
    assert_eq!(WorkflowKind::Shape.name(), "shape");
}

#[test]
fn a_composite_action_is_read_with_its_steps_and_each_uses() {
    let text = "\
name: setup
description: Sets up the toolchain
runs:
  using: composite
  steps:
    - uses: actions/cache@8e5e7e5ab8b370d6c329ec480221332ada57f0ab
    - run: make
      shell: bash
    - uses: ./.github/actions/inner
";
    let action = ActionFile::read(text, &Options::new()).unwrap();
    assert_eq!(
        (action.name(), action.using()),
        (Some("setup"), Some("composite"))
    );
    assert_eq!(action.steps().len(), 3);
    assert_eq!(action.steps()[1].run(), Some("make"));
    let found: Vec<(&str, usize, bool)> = action
        .uses()
        .map(|used| (used.text(), used.line(), used.pinned()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "actions/cache@8e5e7e5ab8b370d6c329ec480221332ada57f0ab",
                6,
                true
            ),
            ("./.github/actions/inner", 9, true),
        ]
    );
}

#[test]
fn an_action_that_runs_no_steps_has_none() {
    let node = ActionFile::read(
        "runs:\n  using: node20\n  main: index.js\n",
        &Options::new(),
    )
    .unwrap();
    assert_eq!((node.name(), node.using()), (None, Some("node20")));
    assert_eq!(node.steps(), []);
    assert_eq!(node.uses().count(), 0);
}

#[test]
fn an_action_file_is_refused_where_a_runner_refuses_it() {
    let refused = |text: &str| {
        let error = ActionFile::read(text, &Options::new()).unwrap_err();
        (error.kind(), error.line())
    };
    assert_eq!(refused("name: a\n"), ("shape", 1));
    assert_eq!(refused("runs: composite\n"), ("shape", 1));
    assert_eq!(refused("runs:\n  steps: {}\n"), ("shape", 2));
    assert_eq!(refused("runs:\n  using: [a]\n"), ("shape", 2));
    assert_eq!(refused("- a\n"), ("shape", 1));
    assert_eq!(refused("runs: [\n"), ("syntax", 2));
}
