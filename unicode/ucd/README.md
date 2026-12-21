# Unicode Character Database source files

Version: **18.0.0**. Downloaded unchanged on 2026-11-12 from `https://www.unicode.org/Public/18.0.0/ucd/`.

It is the newest Unicode version that the pinned `unicode-normalization` crate implements, so the tables and NFKC agree. `unicode-normalization` 0.1.26 is the newest release and its `UNICODE_VERSION` is `(18, 0, 0)`; pin it exactly (`=0.1.26`).

The generator (`unicode/generator`) turns these files into `src/unicode/tables.rs`:
`cargo run --manifest-path unicode/generator/Cargo.toml` rewrites it, and adding `-- --check` fails when it is stale. It
refuses files that differ from `SHA256SUMS` or whose version headers disagree with this file.

SHA-256 (also in `SHA256SUMS`; `sha256sum -c SHA256SUMS` checks them):

```
09c928886a178fcafd93c29e4bd59073a058e5a100b716d425cb563ab50f68c9  DerivedCoreProperties.txt
f438f532e8737bb8a2702126cdf9c4af5e357c58c7acf9d9eb2fc7c1a1d955d6  PropList.txt
8538dea57c184f1ef3783885ea79677b10f6efa06423717157e63712f14d1ad2  SpecialCasing.txt
0736451de439ae7baf1425136617da495e09ee5afbe6e394374db7009ea08950  UnicodeData.txt
```
