# GOL history migration

Source https://github.com/Aeluin-Technologies/Galadril at
ab7fc0fb2ea0b37e926ab74aa2510a313759a657 (main, PR #224).
Destination https://github.com/Aeluin-Technologies/GOL at
fda6b3e04d76947519c9d12fa3b70b6196689f11 before standalone build changes.

In an isolated single-branch clone without tags, run
`git-filter-repo --preserve-commit-hashes --paths-from-file /absolute/path/to/paths`
with git-filter-repo 2.47.0. The adjacent paths file selects the complete
Rust engine, wire schema and bindings, proof, tests and language documentation.
The Kotlin interoperability probe moved unchanged from intake-kotlin to intake.
Filtering both names onto one removes the resulting empty rename.
Service policies, infrastructure, application adapters and host lifecycle
documentation are outside this history. The license follows the source root.

The commit-map retains all 40 nonzero mappings, including the write-denial
and provenance changes 7e95f1596 and 8e907900b. For every mapping the selected
recursive trees match after renaming, including modes and blob IDs. Author
and committer headers (including timestamps and offsets) and complete messages
including sign-offs match byte for byte. Gitleaks reported no findings in the
filtered history or messages. Original OpenPGP commit signatures do not survive
rewriting. The new signed migration commit authenticates this statement, the
path list and the mapping, not the original authors' signatures.
