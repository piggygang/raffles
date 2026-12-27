//! .github/dependabot.yml against the repository. Dependabot says nothing
//! about a lockfile that no entry lists, and opens a pull request that can't
//! pass for a version that is held back on purpose. So here each lockfile has
//! its directory, each exact pin of the manifests is left to a person, and no
//! entry holds a security update back.

use std::path::Path;

const DEPENDABOT: &str = include_str!("../../../../.github/dependabot.yml");
/// The manifests of the three workspaces. The root's names no dependency.
const MANIFESTS: [&str; 3] = [
    include_str!("../../Cargo.toml"),
    include_str!("../../../../clients/rust/Cargo.toml"),
    include_str!("../../../../scripts/fixtures/Cargo.toml"),
];
const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The lines of the one entry for `ecosystem`, without the comments.
fn entry(ecosystem: &str) -> Vec<&'static str> {
    let mut entries = DEPENDABOT
        .split("\n  - package-ecosystem: ")
        .skip(1)
        .filter(|entry| entry.lines().next() == Some(ecosystem));
    let found = entries
        .next()
        .unwrap_or_else(|| panic!("dependabot.yml has no `{ecosystem}` entry"));
    assert!(entries.next().is_none(), "two `{ecosystem}` entries");
    found
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect()
}

/// The directories that the entry for `ecosystem` reads, sorted.
fn directories(ecosystem: &str) -> Vec<String> {
    let mut found: Vec<String> = entry(ecosystem)
        .iter()
        .filter_map(|line| {
            line.strip_prefix("    directory: ")
                .or_else(|| line.strip_prefix("      - ").filter(|d| d.starts_with('/')))
        })
        .map(str::to_owned)
        .collect();
    found.sort_unstable();
    found
}

/// The directories under `directory` that hold a `lockfile`, as Dependabot
/// writes them: from the repository's root, with a slash first. Build output,
/// installed packages and hidden directories are nobody's to update.
fn directories_with(lockfile: &str, directory: &Path, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    if directory.join(lockfile).is_file() {
        found.push(if name.is_empty() { "/" } else { name }.to_owned());
    }
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let child = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() && child != "target" && child != "node_modules" && !child.starts_with('.')
        {
            found.extend(directories_with(
                lockfile,
                &path,
                &format!("{name}/{child}"),
            ));
        }
    }
    found.sort_unstable();
    found
}

/// What the entry for `ecosystem` ignores: each name, with the line under it.
fn ignored(ecosystem: &str) -> Vec<(&'static str, &'static str)> {
    let lines = entry(ecosystem);
    lines
        .iter()
        .zip(lines.iter().skip(1))
        .filter_map(|(line, next)| {
            let name = line.strip_prefix("      - dependency-name: ")?;
            Some((name.trim_matches('"'), next.trim()))
        })
        .collect()
}

/// The dependencies that the manifests require with `operator`, sorted.
fn required_with(operator: char) -> Vec<&'static str> {
    let requirement = format!("\"{operator}");
    let mut found: Vec<&str> = MANIFESTS
        .iter()
        .flat_map(|manifest| manifest.lines())
        .filter(|line| !line.starts_with('#') && line.contains(&requirement))
        .filter_map(|line| line.split_once(" = "))
        .map(|(name, _)| name)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Every lockfile is in a directory that Dependabot reads, each directory it
/// reads has one, and the workflows have their entry.
#[test]
fn dependabot_reads_every_lockfile_and_the_workflows() {
    let repository = Path::new(REPOSITORY).canonicalize().unwrap();
    for (ecosystem, lockfile) in [("cargo", "Cargo.lock"), ("npm", "package-lock.json")] {
        let in_repository = directories_with(lockfile, &repository, "");
        assert!(!in_repository.is_empty(), "no {lockfile}");
        assert_eq!(directories(ecosystem), in_repository, "{ecosystem}");
    }
    assert_eq!(directories("github-actions"), ["/"]);
}

/// Dependabot moves no dependency that a manifest pins to one version (`=`),
/// and it leaves every other one at least its patches. A `~` requirement
/// holds the next minor back, so Dependabot does too.
#[test]
fn dependabot_leaves_what_the_manifests_hold_back() {
    let ignored = ignored("cargo");
    let without_a_patch: Vec<&str> = ignored
        .iter()
        .filter(|(_, types)| types.contains("semver-patch"))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(without_a_patch, required_with('='));

    let held = required_with('~');
    assert!(!held.is_empty());
    for name in held {
        assert!(
            ignored
                .iter()
                .any(|(found, types)| *found == name && types.contains("semver-minor")),
            "{name} is held to its minor, and dependabot.yml doesn't ignore the next"
        );
    }
}

/// An `ignore` by name alone, or by `versions`, stops security updates too.
/// One by `update-types` stops the weekly updates and nothing else.
#[test]
fn dependabot_holds_no_security_update_back() {
    for ecosystem in ["cargo", "npm", "github-actions"] {
        for (name, next) in ignored(ecosystem) {
            assert!(
                next.starts_with("update-types: [\"version-update:semver-"),
                "{name} is ignored by `{next}`"
            );
        }
        assert!(
            !entry(ecosystem)
                .iter()
                .any(|line| line.trim_start().starts_with("versions:")),
            "{ecosystem} ignores by `versions`"
        );
    }
}
