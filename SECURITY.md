# Security policy

Report a vulnerability privately, never in a public issue, pull request or discussion.

## Status of the program

**The program is unaudited, and devnet-only until the mainnet launch.** An external audit comes before that launch ([docs/security.md](docs/security.md), section 13). [deployments.json](deployments.json) says which release each cluster runs.

## Reporting a vulnerability

Use GitHub's [**Report a vulnerability**](https://github.com/piggygang/raffles-program/security/advisories/new) button, on this repository's Security tab. Only you and the maintainers can see the report. If you have no GitHub account, email [info@piggygang.net](mailto:info@piggygang.net) with "security" in the subject.

A report should have:

- the commit or the release
- the instruction, or the file
- what an attacker gains: a prize, a draw fee, an entry's rent, or a say in who wins
- how to reproduce it, best as a failing test ([README](README.md#test)), or as transactions on a local validator or devnet

You get a first reply within 5 working days. Please keep the report private until a fix is out.

## Scope

- **In this repository:** the program, its IDL, the Rust and TypeScript clients, and the scripts and workflows. [docs/security.md](docs/security.md) has what the program defends and whom it trusts, and section 12 the risks already accepted.
- **Elsewhere:** the indexer API ([api.indexer.piggygang.net](https://api.indexer.piggygang.net/v1/collections)) and the web apps aren't in this repository. Email a report about them to [info@piggygang.net](mailto:info@piggygang.net), as [the organization's policy](https://github.com/piggygang/.github/blob/main/SECURITY.md) says.
