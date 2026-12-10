# Provenance and license

Formion Core is a derivative of [wrong-nebula/sculta](https://github.com/wrong-nebula/sculta), licensed under GPL-3.0-or-later in this repository. Credit the upstream project and its contributors for inherited code, algorithms, documentation, examples and benchmarks. Formion's initial import is [929a7755](https://github.com/RolePlayingTech/formion-core/commit/929a7755fc97f9d06e7080b8212e0c17b44ccca7) (2026-12-10), labeled v0.4.6.

## Baseline comparison

A path/blob-SHA comparison against upstream main (reported ref 00e82449f6bc806a746f0d839e329c84250fed1c, 2026-12-10) found 268 of 311 Formion blobs identical at the same path, including 91 of 96 Rust files. The five differing Rust files were CLI main, core export and fs_roots, language lib, and HTTP server main. This compares snapshots, not ancestry, and does not establish the exact imported upstream commit or who authored individual differences.

## Maintenance requirements

- Preserve all existing copyright and license notices and upstream credits. Mark modified files and relevant modification dates as required by the license; do not remove or fabricate authorship.
- Recover and record the precise upstream base revision if possible; maintain an upstream reference and a reviewed diff. Do not rewrite shared Git history or fabricate ancestry to simulate a fork.
- Review dependencies, bundled assets, research data, fonts, examples and binary distribution for their respective licenses; do not assume all assets have the same license as source code.
- Ship required corresponding source and license notices when distributing covered binaries or WASM; see [LICENSE](LICENSE). This note is not a substitute for the license.
- Keep existing Sculta identifiers as compatibility names until a tested migration is planned. New Formion-specific features should be identifiable in commits and release notes.
- Historical Sculta benchmark results remain attributed and dated. Do not market them as independently reproduced Formion results until rerun under documented conditions.
