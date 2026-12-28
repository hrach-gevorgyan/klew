# Changelog

What changed for somebody using Klew. The reasons are in
[docs/DECISIONS.md](docs/DECISIONS.md).

A release needs a `## X.Y.Z` heading here. Its text becomes the release notes.

## Unreleased

The first public draft.

- **`klew impact` no longer lists programs that only share a temporary dataset
  name.** On the sample study, 456 false links are gone.
- **QC coverage follows the comparison.** A dataset counts as checked when a QC
  program compares it with its own rebuild, whatever that rebuild is called.
- **The report no longer calls a dataset "built outside this study"** when the
  first program in the study builds it.
- **`klew --version`** prints the version and the author.
- Every dependency is up to date, with no known security advisories.
- Free to use, not to sell.
