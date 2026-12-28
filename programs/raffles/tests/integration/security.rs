//! docs/security.md against the code. The checklist names, for each item,
//! the tests that show it: here each of them is found. Its table of signers
//! has to have every instruction of the IDL of record, its table of untyped
//! accounts every `UncheckedAccount` of the program's source, and its table
//! of ignored advisories what `.cargo/audit.toml` ignores. The lints and the
//! CI jobs that its items rest on have to be on, and the jobs have to run
//! where section 11 says. So the checklist can't miss an instruction, an
//! account or an advisory that the code gains, or cite a test that is gone.
//! And SECURITY.md, the policy that GitHub shows, has to say how to report a
//! vulnerability, and what the program is today.

const DOCUMENT: &str = include_str!("../../../../docs/security.md");
const INSTRUCTIONS: &str = include_str!("../../../../docs/instructions.md");
const IDL: &str = include_str!("../../../../idls/raffles.json");
const WORKSPACE: &str = include_str!("../../../../Cargo.toml");
const MANIFEST: &str = include_str!("../../Cargo.toml");
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");
const RELEASE: &str = include_str!("../../../../.github/workflows/release.yml");
const CODEQL: &str = include_str!("../../../../.github/workflows/codeql.yml");
const AUDIT: &str = include_str!("../../../../.cargo/audit.toml");

/// The modules of the integration tests.
const INTEGRATION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/integration");
/// The program's sources, with its unit tests.
const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

/// The security policy. It has to be at the root: GitHub looks there before
/// `docs/`, where it would take the checklist for the policy.
const POLICY: &str = include_str!("../../../../SECURITY.md");
const DEPLOYMENTS: &str = include_str!("../../../../deployments.json");

/// One table of a document: the heading it is under, its header's cells,
/// and its rows' cells, each as written.
struct Table {
    heading: &'static str,
    header: Vec<&'static str>,
    rows: Vec<Vec<&'static str>>,
}

fn cells(line: &str) -> Vec<&str> {
    line.trim_matches('|').split('|').map(str::trim).collect()
}

/// Every table of `document`, in its order.
fn tables(document: &'static str) -> Vec<Table> {
    let mut tables = Vec::new();
    let mut heading = "";
    let mut lines = document.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with('#') {
            heading = line;
        }
        if !line.starts_with('|') {
            continue;
        }
        let header = cells(line);
        // The line under the header.
        lines.next();
        let mut rows = Vec::new();
        while let Some(row) = lines.next_if(|row| row.starts_with('|')) {
            rows.push(cells(row));
        }
        tables.push(Table {
            heading,
            header,
            rows,
        });
    }
    tables
}

/// The checklist's tables whose header starts with `first`.
fn tables_with(first: &str) -> Vec<Table> {
    let found: Vec<Table> = tables(DOCUMENT)
        .into_iter()
        .filter(|table| table.header.first() == Some(&first))
        .collect();
    assert!(!found.is_empty(), "docs/security.md has no `{first}` table");
    found
}

/// The single table whose header starts with `header`'s cells.
fn table_with(header: &[&str]) -> Table {
    let mut found: Vec<Table> = tables(DOCUMENT)
        .into_iter()
        .filter(|table| table.header.starts_with(header))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "docs/security.md has one `{header:?}` table"
    );
    found.remove(0)
}

/// What a cell names in backticks, with commas between the names.
fn named(cell: &str) -> Vec<&str> {
    cell.split(", ")
        .map(|name| {
            name.strip_prefix('`')
                .and_then(|name| name.strip_suffix('`'))
                .unwrap_or_else(|| panic!("{name:?} isn't a name in backticks"))
        })
        .collect()
}

/// Whether the test that `cargo test` calls `name` exists. Its leading
/// modules name a file, the longest run of them that names one of the
/// integration tests or of the program's sources, and the rest are the
/// modules that the file declares the test in: `claim::fuzz::<test>` is a
/// test of `tests/integration/claim/fuzz.rs`, and `vrf::tests::<test>` one
/// of the `mod tests` of `src/vrf.rs`.
fn test_exists(name: &str) -> Result<(), String> {
    let segments: Vec<&str> = name.split("::").collect();
    let (test, modules) = segments
        .split_last()
        .filter(|(_, modules)| !modules.is_empty())
        .ok_or_else(|| format!("{name} names no test"))?;
    let (file, inline) = (1..=modules.len())
        .rev()
        .flat_map(|end| [INTEGRATION, SOURCE].map(|root| (root, end)))
        .find_map(|(root, end)| {
            let (path, inline) = modules.split_at(end);
            let file = format!("{root}/{}.rs", path.join("/"));
            std::path::Path::new(&file)
                .is_file()
                .then_some((file, inline))
        })
        .ok_or_else(|| format!("{name}: no file of tests/integration or src"))?;
    let source = std::fs::read_to_string(&file).map_err(|err| format!("{name}: {file}: {err}"))?;
    declared_tests(&source)
        .iter()
        .any(|(modules, found)| found == test && modules.as_slice() == inline)
        .then_some(())
        .ok_or_else(|| format!("{file} has no test {test} in the modules {inline:?}"))
}

/// The tests that `source` declares, each with the modules it is declared
/// in, as rustfmt lays a file out: a test is a `fn <test>() {` with `#[test]`
/// among the attributes right above it, and a module opens with
/// `mod <module> {` and closes with the `}` at its own indentation.
fn declared_tests(source: &str) -> Vec<(Vec<&str>, &str)> {
    let mut tests = Vec::new();
    let mut modules: Vec<(usize, &str)> = Vec::new();
    let mut attributes: Vec<&str> = Vec::new();
    for line in source.lines() {
        let code = line.trim_start();
        let indentation = line.len() - code.len();
        if code.starts_with('}') && modules.last().is_some_and(|(at, _)| *at == indentation) {
            modules.pop();
        }
        let declaration = code
            .strip_prefix("pub(crate) ")
            .or_else(|| code.strip_prefix("pub "))
            .unwrap_or(code);
        if let Some(module) = declaration
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(" {"))
        {
            modules.push((indentation, module));
        }
        if let Some(test) = code
            .strip_prefix("fn ")
            .and_then(|rest| rest.strip_suffix("() {"))
            .filter(|_| attributes.contains(&"#[test]"))
        {
            tests.push((modules.iter().map(|(_, module)| *module).collect(), test));
        }
        if code.starts_with("#[") {
            attributes.push(code);
        } else {
            attributes.clear();
        }
    }
    tests
}

/// Every test that the checklist names exists: in the `Tests` column of an
/// item's table and of the tables of signers and untyped accounts, and in the
/// table of the fuzz tests.
#[test]
fn every_test_the_checklist_names_exists() {
    let mut names = Vec::new();
    for table in tables(DOCUMENT) {
        if table.header.last() == Some(&"Tests") {
            for row in &table.rows {
                let cell = row.last().unwrap();
                assert!(!cell.is_empty(), "{}: {row:?} names no test", table.heading);
                names.extend(named(cell));
            }
        }
        if table.header.first() == Some(&"Test") {
            names.extend(table.rows.iter().flat_map(|row| named(row[0])));
        }
    }
    assert!(names.len() > 100, "{} tests", names.len());

    let missing: Vec<String> = names
        .iter()
        .filter_map(|name| test_exists(name).err())
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

/// What the check above rests on: a test is found in the modules that
/// declare it and in no others, so the name that a renamed module leaves
/// behind is no test's.
#[test]
fn a_test_is_found_in_its_own_modules_only() {
    let source = [
        "fn helper() {",
        "}",
        "",
        "#[cfg(test)]",
        "mod regression_tests {",
        "    #[test]",
        "    fn data_that_stops_short_has_no_hash() {",
        "    }",
        "",
        "    mod nested {",
        "        /// A doc comment.",
        "        #[test]",
        "        #[ignore]",
        "        fn deeper() {",
        "        }",
        "    }",
        "",
        "    fn no_test() {",
        "    }",
        "}",
        "",
        "#[test]",
        "fn at_the_top() {",
        "}",
    ]
    .join("\n");
    assert_eq!(
        declared_tests(&source),
        [
            (
                vec!["regression_tests"],
                "data_that_stops_short_has_no_hash"
            ),
            (vec!["regression_tests", "nested"], "deeper"),
            (vec![], "at_the_top"),
        ]
    );

    assert_eq!(test_exists("vrf::tests::a_request_is_only_oraos"), Ok(()));
    assert!(test_exists("vrf::a_request_is_only_oraos").is_err());
    assert!(test_exists("vrf::regression_tests::a_request_is_only_oraos").is_err());
    assert_eq!(
        test_exists("claim::fuzz::any_batch_enters_exactly_as_the_documents_read_it"),
        Ok(())
    );
    assert!(test_exists("claim::any_batch_enters_exactly_as_the_documents_read_it").is_err());
}

/// Section 3's table of signers has a row for each instruction of the IDL of
/// record, once, in the order of docs/instructions.md, section 2.
#[test]
fn the_document_has_every_instruction_of_the_idl_in_its_order() {
    let documented: Vec<&str> = table_with(&["Instruction", "Who signs"])
        .rows
        .iter()
        .map(|row| named(row[0])[0])
        .collect();

    let idl: serde_json::Value = serde_json::from_str(IDL).unwrap();
    let mut in_idl: Vec<&str> = idl["instructions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|instruction| instruction["name"].as_str().unwrap())
        .collect();
    in_idl.sort_unstable();
    let mut sorted = documented.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, in_idl);

    let listed: Vec<&str> = tables(INSTRUCTIONS)
        .into_iter()
        .find(|table| table.heading == "## 2. The instructions")
        .unwrap()
        .rows
        .iter()
        .map(|row| named(row[0])[0])
        .collect();
    assert_eq!(documented, listed);
}

/// The `UncheckedAccount`s of the accounts structs under `src/instructions`:
/// the instruction, by its file's name, and the account.
fn untyped_accounts() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let directory = format!("{SOURCE}/instructions");
    for entry in std::fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        let instruction = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let source = std::fs::read_to_string(&path).unwrap();
        for line in source.lines().map(str::trim) {
            let Some(field) = line.strip_prefix("pub ") else {
                continue;
            };
            let Some((account, ty)) = field.split_once(": ") else {
                continue;
            };
            if [
                "UncheckedAccount<'info>,",
                "Option<UncheckedAccount<'info>>,",
            ]
            .contains(&ty)
            {
                found.push((instruction.clone(), account.to_owned()));
            }
        }
    }
    found.sort_unstable();
    found
}

/// Section 4's table of untyped accounts has a row for each `UncheckedAccount`
/// of the program's accounts structs, once, and for nothing else.
#[test]
fn the_document_has_every_untyped_account_of_the_source_once() {
    let mut documented: Vec<(String, String)> = table_with(&["Instruction", "Account"])
        .rows
        .iter()
        .map(|row| (named(row[0])[0].to_owned(), named(row[1])[0].to_owned()))
        .collect();
    documented.sort_unstable();

    let in_source = untyped_accounts();
    assert_eq!(in_source.len(), 21, "{in_source:#?}");
    assert_eq!(documented, in_source);
}

/// The items of each area are numbered from 1, in order, and no ID is used
/// twice.
#[test]
fn each_areas_items_are_numbered_in_order() {
    let mut areas: Vec<(&str, u32)> = Vec::new();
    for table in tables_with("Item") {
        for row in &table.rows {
            let (prefix, number) = row[0]
                .split_once('-')
                .unwrap_or_else(|| panic!("{:?} isn't an item's ID", row[0]));
            let number: u32 = number.parse().unwrap();
            match areas.iter_mut().find(|(area, _)| *area == prefix) {
                Some((_, last)) => {
                    assert_eq!(number, *last + 1, "{}", row[0]);
                    *last = number;
                }
                None => {
                    assert_eq!(number, 1, "{}", row[0]);
                    areas.push((prefix, number));
                }
            }
        }
    }
    let prefixes: Vec<&str> = areas.iter().map(|(area, _)| *area).collect();
    assert_eq!(
        prefixes,
        ["SIG", "OWN", "PDA", "CLS", "ARI", "CPI", "REM", "OTH"]
    );
}

/// Section 11 lists each advisory that `.cargo/audit.toml` ignores, and no
/// other.
#[test]
fn the_document_lists_every_advisory_that_cargo_audit_ignores() {
    let mut ignored: Vec<&str> = AUDIT
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix('"')?.strip_suffix("\","))
        .collect();
    let mut documented: Vec<&str> = table_with(&["Advisory"])
        .rows
        .iter()
        .map(|row| row[0])
        .collect();
    ignored.sort_unstable();
    documented.sort_unstable();

    assert!(!ignored.is_empty());
    assert!(ignored.iter().all(|id| id.starts_with("RUSTSEC-")));
    assert_eq!(documented, ignored);
}

/// The policy names both private ways to report, and no reader takes the
/// program for audited or launched before it is. Once `deployments.json`
/// records a mainnet deployment, the policy has to stop saying so.
#[test]
fn the_security_policy_says_how_to_report_and_what_the_program_is() {
    for said in [
        "https://github.com/piggygang/raffles-program/security/advisories/new",
        "mailto:info@piggygang.net",
        "never in a public issue",
    ] {
        assert!(POLICY.contains(said), "SECURITY.md doesn't say `{said}`");
    }

    let deployments: serde_json::Value = serde_json::from_str(DEPLOYMENTS).unwrap();
    let mainnet = deployments["clusters"]["mainnet-beta"]["deployments"]
        .as_array()
        .unwrap();
    for said in ["unaudited", "devnet-only until the mainnet launch"] {
        assert_eq!(
            POLICY.contains(said),
            mainnet.is_empty(),
            "SECURITY.md and `{said}`, with {} mainnet deployments recorded",
            mainnet.len()
        );
    }
}

/// What ARI-4, OTH-4, OTH-5 and OTH-10 rest on: the workspace's lints, which
/// the program takes, the release build's overflow checks, Clippy in CI with
/// every warning an error, the tests in CI, and `cargo audit` on all three
/// lockfiles. The pedantic lints allowed are the five that section 11 counts.
#[test]
fn the_lints_and_the_jobs_that_the_checklist_rests_on_are_on() {
    for line in [
        "unsafe_code = \"deny\"",
        "pedantic = { level = \"warn\", priority = -1 }",
        "unwrap_used = \"warn\"",
        "expect_used = \"warn\"",
        "panic = \"warn\"",
        "arithmetic_side_effects = \"warn\"",
        "indexing_slicing = \"warn\"",
        "wildcard_enum_match_arm = \"warn\"",
        "cast_possible_truncation = \"warn\"",
        "cast_possible_wrap = \"warn\"",
        "cast_sign_loss = \"warn\"",
        "float_arithmetic = \"warn\"",
        "overflow-checks = true",
    ] {
        assert!(
            WORKSPACE.lines().any(|found| found == line),
            "Cargo.toml has no `{line}`"
        );
    }
    let allowed = WORKSPACE
        .lines()
        .filter(|line| line.ends_with("= \"allow\""))
        .count();
    assert_eq!(allowed, 5);
    assert!(DOCUMENT.contains("Five pedantic lints that don't fit an Anchor program"));
    assert!(MANIFEST.contains("[lints]\nworkspace = true"));

    for step in [
        "cargo clippy --workspace --all-targets -- -D warnings",
        "cargo test --workspace",
        "for lock in Cargo.lock clients/rust/Cargo.lock scripts/fixtures/Cargo.lock; do",
        "cargo audit --file \"$lock\"",
        "cargo install cargo-audit --version \"$CARGO_AUDIT_VERSION\" --locked",
    ] {
        assert!(CI.contains(step), "ci.yml has no `{step}`");
    }
    assert!(AUDIT.contains("deny = [\"unsound\"]"));
}

/// GitHub's own runner, as a job names it.
const GITHUBS_RUNNER: &str = "ubuntu-24.04";

/// The organization's runner, for everything but a pull request from a fork,
/// a release's tag, and a copy of the repository under another owner, which
/// get GitHub's.
const OUR_RUNNER: &str = "${{ (github.repository_owner != 'piggygang' \
     || github.ref_type == 'tag' \
     || github.event_name == 'pull_request' \
     && github.event.pull_request.head.repo.full_name != github.repository) \
     && 'ubuntu-24.04' \
     || format('runs-on={0}/runner=2cpu-linux-x64/volume=60gb', github.run_id) }}";

/// The jobs of a workflow, each with the lines under its name: a job's name
/// is a key two spaces in, after `jobs:`.
fn jobs(workflow: &'static str) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut jobs: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in workflow
        .lines()
        .skip_while(|line| *line != "jobs:")
        .skip(1)
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        match line.strip_prefix("  ") {
            Some(key) if !key.starts_with(' ') && !key.is_empty() => {
                let name = key
                    .strip_suffix(':')
                    .unwrap_or_else(|| panic!("{line:?} isn't a job's name"));
                jobs.push((name, Vec::new()));
            }
            _ => jobs.last_mut().unwrap().1.push(line),
        }
    }
    jobs
}

/// The values that a job gives `key`, one of its own keys, four spaces in.
fn values<'a>(job: &[&'a str], key: &str) -> Vec<&'a str> {
    job.iter()
        .filter_map(|line| {
            line.strip_prefix("    ")?
                .strip_prefix(key)?
                .strip_prefix(": ")
        })
        .collect()
}

/// Holds a job to GitHub's runner, or to the line that asks first whose code
/// it has before it takes one of the organization's, and to a timeout: a job
/// without one could hold its runner for hours.
fn assert_asks_whose_code_it_has(name: &str, job: &[&str]) {
    let runner = values(job, "runs-on");
    assert!(
        runner == [GITHUBS_RUNNER] || runner == [OUR_RUNNER],
        "{name} runs on {runner:?}"
    );
    assert_eq!(values(job, "timeout-minutes").len(), 1, "{name}");
}

/// The scopes that a job's token has beyond its workflow's, with what it may
/// do with each: the lines of its `permissions`, six spaces in.
fn permissions<'a>(job: &[&'a str]) -> Vec<&'a str> {
    job.iter()
        .skip_while(|line| **line != "    permissions:")
        .skip(1)
        .map_while(|line| line.strip_prefix("      "))
        .collect()
}

/// Section 11's "Where it runs": a job of CI is on GitHub's runner, or asks
/// first whose code it has before it takes one of the organization's. No
/// workflow names a secret, or runs on an event that would give a fork's pull
/// request one. CI's token only reads.
#[test]
fn ci_keeps_a_forks_code_off_our_runners_and_has_no_key() {
    let ci = jobs(CI);
    for (name, job) in &ci {
        assert_asks_whose_code_it_has(name, job);
    }
    // The two that branch protection requires, by these names.
    for required in ["check", "verifiable"] {
        assert!(ci.iter().any(|(name, _)| *name == required), "{required}");
    }
    // The organization's runner policy, which reads every workflow, is a step
    // of the first, at a commit nobody can move.
    let policy = "      - uses: piggygang/.github/actions/runner-policy@";
    let pins: Vec<&str> = ci[0]
        .1
        .iter()
        .filter_map(|line| line.strip_prefix(policy))
        .collect();
    assert_eq!((ci[0].0, pins.len()), ("check", 1));
    assert!(pins[0].len() == 40 && pins[0].bytes().all(|byte| byte.is_ascii_hexdigit()));

    assert!(CI.contains("\npermissions:\n  contents: read\n\n"));
    assert_eq!(CI.matches("permissions:").count(), 1);
    for workflow in [CI, RELEASE, CODEQL] {
        for word in ["secrets", "pull_request_target", "workflow_run"] {
            assert!(!workflow.contains(word), "a workflow has `{word}`");
        }
    }
}

/// A release's dry run, which a person starts on a branch, can't publish: the
/// gate and the job that makes the files have a token that only reads, and
/// the one job whose token writes starts on a tag's push alone, after them,
/// on GitHub's runner. Nor can it take the place of a run that a push started:
/// the event is part of both workflows' concurrency groups.
#[test]
fn a_dry_run_of_a_release_publishes_nothing() {
    let release = jobs(RELEASE);
    let names: Vec<&str> = release.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["ci", "assemble", "release"]);
    let [(_, ci), (_, assemble), (_, publish)] = &release[..] else {
        unreachable!()
    };

    assert_eq!(values(ci, "uses"), ["./.github/workflows/ci.yml"]);
    assert_eq!(values(assemble, "needs"), ["ci"]);
    assert_asks_whose_code_it_has("assemble", assemble);
    assert_eq!(values(publish, "needs"), ["assemble"]);
    assert_eq!(values(publish, "if"), ["github.event_name == 'push'"]);
    assert_eq!(values(publish, "runs-on"), [GITHUBS_RUNNER]);

    assert!(RELEASE.contains("\npermissions:\n  contents: read\n\n"));
    assert_eq!(RELEASE.matches("permissions:").count(), 2);
    let scopes: Vec<&str> = permissions(publish)
        .into_iter()
        .filter(|line| !line.starts_with('#'))
        .collect();
    assert_eq!(scopes, ["contents: write", "id-token: write"]);
    // The only pushes that start it are those of a version's tag.
    assert!(RELEASE
        .contains("  push:\n    tags: [\"v[0-9]+.[0-9]+.[0-9]+\"]\n  workflow_dispatch:\n\n"));
    for command in ["gh release create", "npm publish"] {
        let at = RELEASE.find(command).unwrap();
        assert!(at > RELEASE.find("\n  release:\n").unwrap(), "{command}");
    }
    for (workflow, group) in [(CI, "ci"), (RELEASE, "release")] {
        let line = format!(
            "\nconcurrency:\n  group: {group}-${{{{ github.event_name }}}}-${{{{ github.ref }}}}\n"
        );
        assert!(workflow.contains(&line), "{group}.yml");
    }
}

/// CodeQL looks at what its default setup did, under the same check names, on
/// the runners of CI: a token that writes nothing but the results, and at
/// most two of its three jobs at once.
#[test]
fn codeql_scans_every_language_where_ci_runs() {
    let codeql = jobs(CODEQL);
    let [(name, analyze)] = &codeql[..] else {
        panic!("codeql.yml has other jobs than `analyze`");
    };
    assert_asks_whose_code_it_has(name, analyze);
    assert_eq!(
        values(analyze, "name"),
        ["Analyze (${{ matrix.language }})"]
    );
    for line in [
        "        language: [rust, javascript-typescript, actions]",
        "      max-parallel: 2",
        "          category: /language:${{ matrix.language }}",
    ] {
        assert!(analyze.contains(&line), "codeql.yml has no `{line}`");
    }

    assert!(CODEQL.contains("\npermissions:\n  contents: read\n\n"));
    assert_eq!(CODEQL.matches("permissions:").count(), 2);
    let scopes: Vec<&str> = permissions(analyze)
        .into_iter()
        .filter(|line| !line.starts_with('#'))
        .collect();
    assert_eq!(scopes, ["contents: read", "security-events: write"]);
    for event in ["  push:\n", "  pull_request:\n", "  schedule:\n"] {
        assert!(CODEQL.contains(event), "codeql.yml doesn't run on {event}");
    }
}
