//! The repository's documents, against what a reader of a public repository
//! can open. The team's issue tracker isn't public, and neither are its other
//! repositories but `.github`, so:
//!
//! - A document says what the work is in plain words ("the VRF spike", "the
//!   first devnet deploy"), never by an issue's ID or link. A code comment may
//!   still cite one.
//! - No file links into another repository of the organisation but
//!   `.github`. The spec and the designs the program follows are in `docs/`.
//! - A relative link in a document names a file of the repository.
//! - A section of the spec or of a design document that a file cites is a
//!   section of its copy in `docs/`, and no file cites a document that the
//!   repository doesn't have.

use std::path::Path;

use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The repository, every Markdown file of which is held here.
const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The organisation's repositories that a file may link to: this one, and
/// `.github`, whose profile and templates are public. This one's name before
/// its rename isn't here: a link by it only works through GitHub's redirect.
const PUBLIC_REPOSITORIES: [&str; 2] = ["raffles", ".github"];

/// The prefixes of the tracker's teams whose issues the documents could name:
/// the program's own, and the one the spec and its designs began under.
const TEAMS: [&str; 2] = ["PIG-", "ALG-"];

/// The spec and the design documents in `docs/`, each with the names that
/// cite it: "spec §10", "Holder-proof §4", "prize escrow §7".
const DESIGNS: [(&str, &[&str]); 5] = [
    ("spec.md", &["spec"]),
    ("holder-proof.md", &["holder-proof", "holder proof"]),
    ("prize-escrow.md", &["prize escrow"]),
    ("registries.md", &["registries"]),
    ("rules.md", &["rules"]),
];

/// Citations of documents that stay with the services and the app: the system
/// architecture, its decisions and the app's rules template.
const NOT_HERE: [&str; 4] = ["architecture §", "architecture R", "ADR-", "template §"];

/// The hidden directories that the repository has files in. Any other is git's,
/// a tool's or an editor's.
const HIDDEN_DIRECTORIES: [&str; 2] = [".cargo", ".github"];

/// The files under `directory` whose names end in one of `extensions`, or
/// every file for none, with what they hold: no build output, no installed
/// packages, and no hidden directory but the repository's own. A file that
/// isn't UTF-8 holds no text.
fn files(directory: &Path, extensions: &[&str]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|err| panic!("reading {}: {err}", directory.display()));
    for entry in entries {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            let skipped = name == "target"
                || name == "node_modules"
                || (name.starts_with('.') && !HIDDEN_DIRECTORIES.contains(&name.as_str()));
            if !skipped {
                found.extend(files(&path, extensions));
            }
        } else if extensions.is_empty()
            || path
                .extension()
                .is_some_and(|extension| extensions.iter().any(|wanted| extension == *wanted))
        {
            if let Ok(text) = std::fs::read_to_string(&path) {
                found.push((path.display().to_string(), text));
            }
        }
    }
    found
}

/// The Markdown files of the repository, with what they hold.
fn documents(repository: &Path) -> Vec<(String, String)> {
    files(repository, &["md"])
}

/// The repository, as a canonical path.
fn repository() -> std::path::PathBuf {
    Path::new(REPOSITORY).canonicalize().unwrap()
}

/// Whether `file` is this one, whose tests spell out what they look for.
fn is_this_file(file: &str) -> bool {
    Path::new(file).ends_with(file!())
}

/// The issues that `text` names: a tracker team's prefix with a number, or a
/// link into the tracker.
fn issues_named(text: &str) -> Vec<String> {
    let ids = TEAMS.iter().flat_map(|team| {
        text.match_indices(team).filter_map(move |(at, _)| {
            let number: String = text[at + team.len()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            (!number.is_empty()).then(|| format!("{team}{number}"))
        })
    });
    let links = text
        .match_indices("linear.app")
        .map(|(_, link)| link.to_owned());
    ids.chain(links).collect()
}

/// No Markdown file of the repository names an issue: the README, `docs/`,
/// CLAUDE.md, the fixtures' READMEs and `.github`'s templates among them.
#[test]
fn no_document_names_an_issue_of_the_tracker() {
    let repository = repository();
    let documents = documents(&repository);
    for name in [
        "README.md",
        "CLAUDE.md",
        "docs/security.md",
        "docs/spec.md",
        "docs/spikes/pig-114-vrf-on-devnet.md",
        ".github/pull_request_template.md",
    ] {
        let path = repository.join(name).display().to_string();
        assert!(
            documents.iter().any(|(file, _)| *file == path),
            "{name} isn't among the documents"
        );
    }
    for (file, text) in documents {
        let issues = issues_named(&text);
        assert!(
            issues.is_empty(),
            "{file} names {issues:?}: say what the work is instead"
        );
    }
}

/// What the check above rests on: an issue is found by its ID or its link,
/// and a spike's file name or a branch name's pattern is no issue.
#[test]
fn an_issue_is_found_by_its_id_or_its_link() {
    assert_eq!(
        issues_named("as PIG-114 §3 has it, and PIG-80's cases"),
        ["PIG-114", "PIG-80"]
    );
    assert_eq!(issues_named("issue **ALG-578**"), ["ALG-578"]);
    assert_eq!(
        issues_named("https://linear.app/piggygang/issue/PIG-237"),
        ["PIG-237", "linear.app"]
    );
    assert!(issues_named(
        "[VRF spike](spikes/pig-114-vrf-on-devnet.md), `feature/pig-NNN-<slug>`, PIG-"
    )
    .is_empty());
}

/// The organisation's repositories that `text` links to, by name, in lowercase:
/// GitHub reads an owner and a repository in any case. A link is a page of
/// one, a raw file, its address for git over SSH or for the API, or a
/// workflow's `uses:` of its action.
fn repositories_linked(text: &str) -> Vec<String> {
    let text = text.to_ascii_lowercase();
    [
        "github.com/piggygang/",
        "githubusercontent.com/piggygang/",
        "github.com:piggygang/",
        "api.github.com/repos/piggygang/",
        "uses: piggygang/",
    ]
    .iter()
    .flat_map(|host| {
        text.match_indices(host).filter_map(|(at, _)| {
            let name: String = text[at + host.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            // A name ends in no period: that one is the sentence's.
            let name = name.trim_end_matches('.');
            let name = name.strip_suffix(".git").unwrap_or(name);
            (!name.is_empty()).then(|| name.to_owned())
        })
    })
    .collect()
}

/// Every file of the repository links only into this repository and
/// `.github`: no document sends a reader into a private one, and the README
/// explains the program without leaving the repository.
#[test]
fn no_file_links_into_a_private_repository() {
    let files = files(&repository(), &[]);
    // The check reads code and manifests too, not only the documents, and the
    // repository's hidden files.
    for name in [
        "README.md",
        "Cargo.toml",
        "package.json",
        "idl-drift.sh",
        ".cargo/audit.toml",
        ".coderabbit.yaml",
        ".github/workflows/ci.yml",
    ] {
        assert!(
            files
                .iter()
                .any(|(file, _)| Path::new(file).ends_with(name)),
            "{name} isn't among the files"
        );
    }
    assert!(files.iter().any(|(file, _)| is_this_file(file)));
    for (file, text) in files.iter().filter(|(file, _)| !is_this_file(file)) {
        for name in repositories_linked(text) {
            assert!(
                PUBLIC_REPOSITORIES.contains(&name.as_str()),
                "{file} links to piggygang/{name}, which isn't public: link to \
                 a copy in this repository instead"
            );
        }
    }
}

/// What the check above rests on: a repository is named up to the end of
/// its name, and the organisation itself is no repository.
#[test]
fn a_repository_is_found_by_its_name() {
    // The private link comes in two pieces, so that a search of the
    // repository for one finds none.
    assert_eq!(
        repositories_linked(concat!(
            "[spec](https://github.com/",
            "piggygang/applications/blob/main/docs/x.md), \
             git clone https://github.com/piggygang/raffles.git, \
             https://raw.githubusercontent.com/piggygang/raffles/v1/idls, \
             https://github.com/piggygang/.github, https://github.com/piggygang and \
             https://github.com/piggygang/, https://GitHub.com/",
            "PiggyGang/Applications, git@github.com:",
            "piggygang/applications.git. See https://github.com/piggygang/raffles. \
             - uses: piggygang/raffles/.github/actions/idl-drift@v1"
        )),
        [
            "applications",
            "raffles",
            ".github",
            "applications",
            "raffles",
            "raffles",
            "applications",
            "raffles"
        ]
    );
}

/// What starts a line of a comment in `file`, by its extension. A Markdown
/// file has no comments: its `#` is a heading and its `*` a list's item.
fn comment_markers(file: &str) -> &'static [&'static str] {
    match Path::new(file).extension().and_then(|name| name.to_str()) {
        Some("rs") => &["///", "//!", "//", "*"],
        Some("mjs" | "ts") => &["//", "*"],
        Some("sh" | "toml") => &["#"],
        _ => &[],
    }
}

/// What a file says, as a reader of its Markdown sees it.
struct Prose {
    /// Its text, without the marks: each paragraph, heading, list item and
    /// table cell on a line of its own, however the file wraps it.
    text: String,
    /// Each link's target, and where in `text` the link ends.
    links: Vec<(String, usize)>,
}

/// The text of `html`, without its tags: a `<br>` reads as a space, and a
/// comment as it is written, since it may cite too.
fn untagged(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        let end = tag
            .find('>')
            .filter(|_| tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/'));
        if let Some(end) = end {
            if tag[..end].to_ascii_lowercase().starts_with("br") {
                text.push(' ');
            }
            rest = &tag[end + 1..];
        } else {
            text.push('<');
            rest = tag;
        }
    }
    text + rest
}

/// What `file` says, which holds `held`. Code is read as its comments are,
/// which are Markdown too: line by line, without the comment markers.
fn prose(file: &str, held: &str) -> Prose {
    let markers = comment_markers(file);
    let uncommented: String = held
        .lines()
        .flat_map(|line| {
            let line = line.trim();
            let line = markers
                .iter()
                .find_map(|marker| line.strip_prefix(marker))
                .unwrap_or(line);
            [line.trim_start(), "\n"]
        })
        .collect();
    let markdown = if markers.is_empty() {
        held
    } else {
        &uncommented
    };

    let mut text = String::with_capacity(markdown.len());
    let mut links = Vec::new();
    let mut open = Vec::new();
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                open.push(dest_url.into_string());
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                links.push((open.pop().unwrap(), text.len()));
            }
            Event::Start(Tag::Emphasis | Tag::Strong)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong) => {}
            Event::Start(_) | Event::End(_) => text.push('\n'),
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            Event::Text(said) | Event::Code(said) => text.push_str(&said),
            Event::Html(said) | Event::InlineHtml(said) => text.push_str(&untagged(&said)),
            _ => {}
        }
    }
    Prose { text, links }
}

/// Whether a link's target is a file of the repository: no scheme, no
/// host, no anchor alone, and no variable that a release fills in.
fn is_relative(target: &str) -> bool {
    !(target.contains("://")
        || target.starts_with("//")
        || target.starts_with('#')
        || target.starts_with("mailto:")
        || target.contains("${"))
}

/// The path that a link's `target` names: decoded, and without the query and
/// the anchor that may follow it.
fn path_named(target: &str) -> String {
    let path = target.split(['?', '#']).next().unwrap();
    percent_decode_str(path).decode_utf8_lossy().into_owned()
}

/// The file of the repository that a link in `file` names, from the root: a
/// relative link's, or a page of this repository on GitHub. Nothing says that
/// it is there.
fn file_linked(file: &str, target: &str) -> Option<String> {
    let path = path_named(target);
    let page = PUBLIC_REPOSITORIES
        .iter()
        .filter(|name| **name != ".github")
        .find_map(|name| path.split_once(&format!("github.com/piggygang/{name}/blob/")));
    if let Some((_, page)) = page {
        // The branch, the tag or the commit comes first.
        return page.split_once('/').map(|(_, path)| path.to_owned());
    }
    if !is_relative(target) {
        return None;
    }
    let file = Path::new(file);
    let file = file.strip_prefix(repository()).unwrap_or(file);
    let directory = file.parent().unwrap().to_string_lossy();
    let from = if path.starts_with('/') {
        ""
    } else {
        &directory
    };
    let mut parts = Vec::new();
    for part in from.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Every relative link of a document names a file or a directory of the
/// repository, from the document's own directory, or from the repository's root
/// for one that starts with `/`, as GitHub has it: the design documents link
/// each other in `docs/`, and nothing links to a file that moved or that the
/// repository doesn't have.
#[test]
fn every_relative_link_names_a_file_of_the_repository() {
    let repository = repository();
    let documents = documents(&repository);
    let mut checked = 0;
    for (file, text) in &documents {
        let directory = Path::new(file).parent().unwrap();
        let links = prose(file, text).links;
        for (target, _) in links.iter().filter(|(target, _)| is_relative(target)) {
            let path = path_named(target);
            let resolved = path
                .strip_prefix('/')
                .map_or_else(|| directory.join(&path), |path| repository.join(path))
                .canonicalize()
                .unwrap_or_else(|err| panic!("{file} links to {target}, which isn't there: {err}"));
            assert!(
                resolved.starts_with(&repository),
                "{file} links to {target}, outside the repository"
            );
            checked += 1;
        }
    }
    // The design documents' links to each other are among them.
    assert!(checked > 100, "only {checked} relative links");
}

/// What the check above rests on: a link's target is read as Markdown has it,
/// and only a target in the repository is relative.
#[test]
fn a_link_is_read_as_markdown_has_it() {
    let targets = |markdown| {
        prose("a.md", markdown)
            .links
            .into_iter()
            .map(|(target, _)| target)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        targets(
            "[spec](spec.md) §4, [x](https://x.y/z) and [r](#a), [d](missing.md \"Design\"), \
             [s](<my spec.md> \"Spec\"), [b](design(v2).md), ([`p`](/docs/a.md)), [e]("
        ),
        [
            "spec.md",
            "https://x.y/z",
            "#a",
            "missing.md",
            "my spec.md",
            "design(v2).md",
            "/docs/a.md"
        ]
    );
    // A reference link's target is its definition's.
    assert_eq!(
        targets(
            "A [design][d] and the [spec].\n\n[d]: missing.md \"Design\"\n[spec]: <my spec.md>\n"
        ),
        ["missing.md", "my spec.md"]
    );
    // Code holds no links.
    assert_eq!(
        targets("`[design](path.md)`\n\n```\n[design](path.md)\n\n[d]: path.md\n```\n\n[d]\n"),
        Vec::<String>::new()
    );
    for (target, path) in [
        ("../docs/spec.md#4--x", "../docs/spec.md"),
        ("/docs/spec.md?plain=1#L3", "/docs/spec.md"),
        ("my%20spec%28v2%29.md", "my spec(v2).md"),
    ] {
        assert_eq!(path_named(target), path);
    }
    assert!(is_relative("../../docs/holder-proof.md#4--the-rule"));
    assert!(!is_relative("${REPOSITORY}/blob/${TAG}/docs/releases.md"));
    assert!(!is_relative("https://github.com/piggygang/raffles"));
    assert!(!is_relative("//github.com/piggygang"));
}

/// A citation of a design document: the document's file, and what is cited
/// in it, as written ("§7c", "D14", "RD5", "E-C10").
#[derive(Debug, PartialEq)]
struct Citation {
    document: &'static str,
    cited: String,
}

/// The citations of the design documents in `file`, which says `prose`: a
/// document's name, then a section ("spec §10", "registries §7c",
/// "Holder-proof §4"), a decision ("spec D14", "registries RD5"), a finding
/// ("spec R2") or an edge case ("spec E-C10"); or a link to its copy, whatever
/// the link's text, then the same ("[prize escrow design](prize-escrow.md)
/// §7"). A name ends a word only where no letter or digit comes before it, so
/// "subspec" is none.
fn citations(file: &str, prose: &Prose) -> Vec<Citation> {
    let Prose { text, links } = prose;
    let linked: Vec<(Option<String>, usize)> = links
        .iter()
        .map(|(target, end)| (file_linked(file, target), *end))
        .collect();
    // ASCII lowercase keeps every byte where it was.
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    for (document, names) in DESIGNS {
        // Where the document's name ends, or a link to it. A name that ends a
        // link is what the link says it is.
        let named = names.iter().flat_map(|name| {
            lower.match_indices(name).filter_map(|(at, _)| {
                let before = lower[..at].chars().next_back();
                let end = at + name.len();
                let end = end
                    + lower[end..]
                        .strip_prefix(" design")
                        .map_or(0, |_| " design".len());
                (!before.is_some_and(char::is_alphanumeric)
                    && links.iter().all(|(_, link)| *link != end))
                .then_some(end)
            })
        });
        let copy = format!("docs/{document}");
        let linked = linked
            .iter()
            .filter(|(file, _)| file.as_ref() == Some(&copy))
            .map(|(_, end)| *end);
        let mut starts: Vec<usize> = named.chain(linked).collect();
        starts.sort_unstable();
        for start in starts {
            // A group cites each of its members: "§4 to §6", "§3, §4 and §7c".
            let mut next = text[start..].strip_prefix(' ');
            while let Some((cited, after)) = next.and_then(|rest| cited_at(document, rest)) {
                found.push(Citation { document, cited });
                next = [", and ", ", ", " and ", " or ", " to ", "–"]
                    .iter()
                    .find_map(|joint| after.strip_prefix(joint));
            }
        }
    }
    found
}

/// The section, decision, finding or edge case of `document` that `rest`
/// starts with, as written ("§7c", "D14", "RD5", "E-C10"), and what follows it.
fn cited_at<'a>(document: &str, rest: &'a str) -> Option<(String, &'a str)> {
    let kind = if rest.starts_with('§') {
        "§"
    } else if document == "registries.md" && rest.starts_with("RD") {
        "RD"
    } else if document == "spec.md" && (rest.starts_with('D') || rest.starts_with('R')) {
        &rest[..1]
    } else if document == "spec.md"
        && rest
            .strip_prefix("E-")
            .is_some_and(|group| group.starts_with(|c: char| c.is_ascii_uppercase()))
    {
        &rest[..3]
    } else {
        return None;
    };
    let after = &rest[kind.len()..];
    let digits = after.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    // A letter is a subsection only where the word ends: "§7c", "§7c's", but
    // not "§2 and".
    let letter = after[digits..]
        .chars()
        .next()
        .filter(|c| kind == "§" && c.is_ascii_lowercase())
        .filter(|_| {
            !after[digits + 1..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
        })
        .map_or(0, char::len_utf8);
    let end = kind.len() + digits + letter;
    Some((rest[..end].to_owned(), &rest[end..]))
}

/// Whether the design document `text` has what `cited` names: a section
/// "## §N — …", a subsection "### a — …" of it, a row of its decisions or of
/// its edge cases, or a finding. A mention isn't enough: a document that only
/// cites a decision doesn't have it.
fn has(text: &str, cited: &str) -> bool {
    if let Some(section) = cited.strip_prefix('§') {
        let digits: String = section.chars().take_while(char::is_ascii_digit).collect();
        let heading = format!("## §{digits} — ");
        let mut lines = text.lines().skip_while(|line| !line.starts_with(&heading));
        if lines.next().is_none() {
            return false;
        }
        return match section[digits.len()..].chars().next() {
            None => true,
            Some(letter) => lines
                .take_while(|line| !line.starts_with("## "))
                .any(|line| line.starts_with(&format!("### {letter} — "))),
        };
    }
    let row = format!("| {cited} |");
    // A finding is a row of the updates it led to, or named where the text
    // settles it: "(R17)", "(resolves R4)".
    if cited.starts_with('R') && !cited.starts_with("RD") {
        return text.lines().any(|line| line.starts_with(&row))
            || ["(", "(resolves ", "(Resolves "].iter().any(|opening| {
                let named = format!("{opening}{cited}");
                text.match_indices(&named).any(|(at, _)| {
                    !text[at + named.len()..].starts_with(|c: char| c.is_ascii_digit())
                })
            });
    }
    // A decision or an edge case is a row of the section of its kind, not of a
    // table that says what one changes.
    let title = if cited.starts_with("E-") {
        " — Edge cases & failure modes"
    } else {
        " — Decisions"
    };
    text.lines()
        .skip_while(|line| !(line.starts_with("## §") && line.ends_with(title)))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .any(|line| line.starts_with(&row))
}

/// A section, decision, finding or edge case of the spec or of a design
/// document that a document, the program, a test or a script cites is in its
/// copy in `docs/`: the copies keep the sections they were cited by when they
/// moved here, and a citation can't name one that a revision removed. No file
/// cites a document that stayed with the services or the app.
#[test]
fn every_design_document_cited_is_here() {
    let repository = repository();
    let designs: Vec<(&str, String)> = DESIGNS
        .iter()
        .map(|(document, _)| {
            let path = repository.join("docs").join(document);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("reading {}: {err}", path.display()));
            (*document, text)
        })
        .collect();
    let files = files(&repository, &["md", "rs", "sh", "mjs", "ts", "toml"]);
    assert!(files.iter().any(|(file, _)| is_this_file(file)));
    let mut checked = 0;
    let mut wrong = Vec::new();
    for (file, text) in files.iter().filter(|(file, _)| !is_this_file(file)) {
        let prose = prose(file, text);
        for citation in citations(file, &prose) {
            let (_, design) = designs
                .iter()
                .find(|(document, _)| *document == citation.document)
                .unwrap();
            if !has(design, &citation.cited) {
                wrong.push(format!(
                    "{file} cites {} {}, which docs/{} doesn't have",
                    citation.document, citation.cited, citation.document
                ));
            }
            checked += 1;
        }
        let lower = prose.text.to_ascii_lowercase();
        for cited in NOT_HERE {
            if lower.contains(&cited.to_ascii_lowercase()) {
                wrong.push(format!(
                    "{file} cites `{cited}`, which this repository doesn't have: \
                     say what it holds instead"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // The program's documents cite the spec and the designs hundreds of times.
    assert!(checked > 500, "only {checked} citations");
}

/// What the check above rests on: a citation is read with its document, and
/// the sections, decisions and findings are found where a document has them.
#[test]
fn a_citation_is_read_with_its_document() {
    fn cited_in(file: &str, text: &str) -> Vec<String> {
        citations(file, &prose(file, text))
            .into_iter()
            .map(|citation| format!("{} {}", citation.document, citation.cited))
            .collect()
    }
    fn cited(text: &str) -> Vec<String> {
        cited_in("docs/a.md", text)
    }
    assert_eq!(
        cited("Spec §4 to §6, spec D14, the spec, spec R2 and subspec §3"),
        ["spec.md §4", "spec.md §6", "spec.md D14", "spec.md R2"]
    );
    assert_eq!(
        cited("registries §3, §4, §7c, and §11 Q2, spec D3 and §8, spec §3–§7 or D9"),
        [
            "spec.md D3",
            "spec.md §8",
            "spec.md §3",
            "spec.md §7",
            "spec.md D9",
            "registries.md §3",
            "registries.md §4",
            "registries.md §7c",
            "registries.md §11"
        ]
    );
    assert_eq!(
        cited("registries §7c's checklist, Registries RD5, registries §11, Q1"),
        [
            "registries.md §7c",
            "registries.md RD5",
            "registries.md §11"
        ]
    );
    assert_eq!(
        cited("Holder-proof §4, holder proof §7, prize escrow design §6, rules §5"),
        [
            "holder-proof.md §4",
            "holder-proof.md §7",
            "prize-escrow.md §6",
            "rules.md §5"
        ]
    );
    assert_eq!(
        cited("[prize escrow design](prize-escrow.md) §7, [rules](rules.md), §2 a"),
        ["prize-escrow.md §7"]
    );
    assert_eq!(
        cited(
            "[a](spec.md \"Spec\") §9, [b](../docs/spec.md#a) D9, [c](<spec.md> (S)) R9, \
             [d](my-spec.md) §8, [the **spec**][s] §7, [spec](rules.md) §6, \
             [f](/docs/sp%65c.md?plain=1#a) §5\n\n[s]: spec.md"
        ),
        [
            "spec.md §9",
            "spec.md D9",
            "spec.md R9",
            "spec.md §7",
            "spec.md §5",
            "rules.md §6"
        ]
    );
    // Another file of the same name is no copy, and a page of one is.
    assert_eq!(
        cited(
            "[spec](https://example.org/spec.md) §1, [spec](../spec.md) §2, [a](docs/spec.md) §3, \
             [a](https://github.com/piggygang/raffles/blob/v1.0.0/docs/spec.md#a) §4"
        ),
        ["spec.md §4"]
    );
    assert_eq!(
        cited_in("README.md", "[a](docs/spec.md) §3"),
        ["spec.md §3"]
    );
    // HTML is read without its tags, and with its comments.
    assert_eq!(
        cited(
            "spec <strong>§4</strong>, <b>spec</b> D3, spec<br/>R2 <!-- spec §8 -->\n\n\
             <p>the spec <i>§9</i></p>"
        ),
        [
            "spec.md §4",
            "spec.md D3",
            "spec.md R2",
            "spec.md §8",
            "spec.md §9"
        ]
    );
    assert_eq!(
        cited("Spec E-C10: x, spec R2, E-S8 and E-S9, spec E-c1, rules E-C1"),
        [
            "spec.md E-C10",
            "spec.md R2",
            "spec.md E-S8",
            "spec.md E-S9"
        ]
    );
    // A citation may wrap, in a comment too, but not past a blank line.
    assert_eq!(
        cited("- the spec\n  D3, prize escrow\n§4 and the spec\n\n§5"),
        ["spec.md D3", "prize-escrow.md §4"]
    );
    assert_eq!(
        cited_in(
            "a.rs",
            "the spec\n    /// D22, prize escrow\n//! §4,\n//! §5 and the spec\n//!\n//! D1"
        ),
        ["spec.md D22", "prize-escrow.md §4", "prize-escrow.md §5"]
    );
    assert_eq!(cited_in("a.rs", "/** the spec\n * §9\n */"), ["spec.md §9"]);
    assert_eq!(cited_in("a.sh", "# the spec\n# D3"), ["spec.md D3"]);
    assert_eq!(cited_in("a.ts", "/** the spec\n * D3 */"), ["spec.md D3"]);
    assert_eq!(cited("> the spec\n> D3"), ["spec.md D3"]);
    // Nor into the next item, heading or row.
    for marker in ["- ", "* ", "+ ", "2. ", "3) ", "# ", "| "] {
        assert_eq!(
            cited(&format!("{marker}Read the spec\n{marker}D999 is a label")),
            Vec::<String>::new(),
            "{marker}"
        );
    }
    for comment in [
        "/// - Read the spec\n/// - D999 is a label",
        "/// * Read the spec\n/// * D999 is a label",
        "/**\n * - Read the spec\n * - D999 is a label\n */",
    ] {
        assert_eq!(cited_in("a.rs", comment), Vec::<String>::new(), "{comment}");
    }
    assert_eq!(
        cited("the rules template §2, rules, §2 and §3"),
        Vec::<String>::new()
    );

    let design = "## §7 — Admin flows\n\n### a — Bootstrap\n\n## §8 — X\n\n### b — Y\n\
                  (resolves R4), (R17), see spec D99, R14 and R99\n\n\
                  ## §11 — Edge cases & failure modes\n\n| E-C1 | Case |\n\nE-C9\n\n\
                  ## §14 — Decisions\n\n| D14 | Config |\n\n\
                  ## §16 — Sign-off\n\n| R2 | Close gate |\n| D20 | Rules |\n";
    assert!(has(design, "§7"));
    assert!(has(design, "§7a"));
    assert!(!has(design, "§7b"));
    assert!(!has(design, "§9"));
    assert!(has(design, "D14"));
    assert!(!has(design, "D1"));
    // Cited, or changed by an update, and no decision of the document.
    assert!(!has(design, "D99"));
    assert!(!has(design, "D20"));
    assert!(has(design, "E-C1"));
    assert!(!has(design, "E-C9"));
    assert!(!has(design, "E-C10"));
    for finding in ["R2", "R4", "R17"] {
        assert!(has(design, finding), "{finding}");
    }
    for finding in ["R1", "R14", "R99"] {
        assert!(!has(design, finding), "{finding}");
    }
}
