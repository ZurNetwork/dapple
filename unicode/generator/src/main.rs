//! Builds `src/unicode/tables.rs` from the Unicode Character Database files in `unicode/ucd/`.
//!
//! ```text
//! cargo run --manifest-path unicode/generator/Cargo.toml            # rewrite the tables
//! cargo run --manifest-path unicode/generator/Cargo.toml -- --check # fail if they are stale
//! ```
//!
//! It reads four files (`UnicodeData.txt`, `SpecialCasing.txt`, `PropList.txt`,
//! `DerivedCoreProperties.txt`), refuses any whose SHA-256 differs from `SHA256SUMS`, refuses a
//! set whose version headers disagree with each other or with `README.md`, and writes one Rust
//! file holding that one version. It uses the standard library only.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The general categories, as UnicodeData.txt spells them. Must match `GeneralCategory` in
/// `src/unicode/mod.rs`. `Cn` is not listed in UnicodeData: it is every code point left over.
const CATEGORIES: [&str; 30] = [
    "Lu", "Ll", "Lt", "Lm", "Lo", "Mn", "Mc", "Me", "Nd", "Nl", "No", "Pc", "Pd", "Ps", "Pe", "Pi",
    "Pf", "Po", "Sm", "Sc", "Sk", "So", "Zs", "Zl", "Zp", "Cc", "Cf", "Cs", "Co", "Cn",
];

const FILES: [&str; 4] = [
    "UnicodeData.txt",
    "SpecialCasing.txt",
    "PropList.txt",
    "DerivedCoreProperties.txt",
];

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let check = std::env::args().skip(1).any(|a| a == "--check");
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("unicode generator: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ucd = root.join("unicode/ucd");
    let out = root.join("src/unicode/tables.rs");

    verify_checksums(&ucd)?;
    let read = |name: &str| {
        fs::read_to_string(ucd.join(name)).map_err(|e| format!("cannot read {name}: {e}"))
    };
    let unicode_data = read("UnicodeData.txt")?;
    let special_casing = read("SpecialCasing.txt")?;
    let prop_list = read("PropList.txt")?;
    let derived = read("DerivedCoreProperties.txt")?;

    let version = agreed_version(
        &ucd,
        &[
            ("SpecialCasing", &special_casing),
            ("PropList", &prop_list),
            ("DerivedCoreProperties", &derived),
        ],
    )?;

    let generated = render(
        version,
        &general_category(&unicode_data)?,
        &property(&prop_list, "White_Space")?,
        &property(&derived, "Default_Ignorable_Code_Point")?,
        &lowercase(&unicode_data, &special_casing)?,
    );

    if check {
        let current = fs::read_to_string(&out).map_err(|e| format!("cannot read {out:?}: {e}"))?;
        if current != generated {
            return Err(format!(
                "{out:?} is stale: rerun the generator without --check and commit the result"
            ));
        }
        println!(
            "src/unicode/tables.rs is up to date (Unicode {}.{}.{})",
            version.0, version.1, version.2
        );
    } else {
        fs::write(&out, generated).map_err(|e| format!("cannot write {out:?}: {e}"))?;
        println!(
            "wrote src/unicode/tables.rs (Unicode {}.{}.{})",
            version.0, version.1, version.2
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Source checks
// ---------------------------------------------------------------------------------------------

fn verify_checksums(ucd: &Path) -> Result<()> {
    let sums = fs::read_to_string(ucd.join("SHA256SUMS"))
        .map_err(|e| format!("cannot read SHA256SUMS: {e}"))?;
    let mut expected = BTreeMap::new();
    for line in sums.lines().filter(|l| !l.trim().is_empty()) {
        let (hash, name) = line
            .split_once(char::is_whitespace)
            .ok_or_else(|| format!("bad SHA256SUMS line: {line}"))?;
        expected.insert(
            name.trim().trim_start_matches('*').to_string(),
            hash.to_string(),
        );
    }
    for name in FILES {
        let bytes = fs::read(ucd.join(name)).map_err(|e| format!("cannot read {name}: {e}"))?;
        let want = expected
            .get(name)
            .ok_or_else(|| format!("SHA256SUMS has no line for {name}"))?;
        let got = sha256_hex(&bytes);
        if &got != want {
            return Err(format!(
                "{name} does not match SHA256SUMS (got {got}, want {want})"
            ));
        }
    }
    Ok(())
}

/// The version every headed file names, which must also be the one `README.md` records.
fn agreed_version(ucd: &Path, headed: &[(&str, &String)]) -> Result<(u8, u8, u8)> {
    let mut found: Option<(u8, u8, u8)> = None;
    for (name, text) in headed {
        let first = text.lines().next().unwrap_or_default();
        let version = first
            .strip_prefix("# ")
            .and_then(|s| s.strip_prefix(*name))
            .and_then(|s| s.strip_prefix('-'))
            .and_then(|s| s.strip_suffix(".txt"))
            .ok_or_else(|| format!("{name}: unexpected first line {first:?}"))?;
        let parsed = parse_version(version)?;
        match found {
            Some(v) if v != parsed => {
                return Err(format!("{name} is Unicode {version}, the others are {v:?}"));
            }
            _ => found = Some(parsed),
        }
    }
    let version = found.ok_or("no headed files")?;
    let readme = fs::read_to_string(ucd.join("README.md"))
        .map_err(|e| format!("cannot read README.md: {e}"))?;
    let recorded = readme
        .lines()
        .find_map(|l| l.strip_prefix("Version: **"))
        .and_then(|s| s.split("**").next())
        .ok_or("README.md has no `Version: **x.y.z**` line")?;
    if parse_version(recorded)? != version {
        return Err(format!(
            "README.md records {recorded}, the files are {version:?}"
        ));
    }
    Ok(version)
}

fn parse_version(text: &str) -> Result<(u8, u8, u8)> {
    let parts: Vec<u8> = text
        .split('.')
        .map(|p| {
            p.parse::<u8>()
                .map_err(|e| format!("bad version {text:?}: {e}"))
        })
        .collect::<Result<_>>()?;
    match parts[..] {
        [a, b, c] => Ok((a, b, c)),
        _ => Err(format!("bad version {text:?}")),
    }
}

// ---------------------------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------------------------

fn hex(text: &str) -> Result<u32> {
    u32::from_str_radix(text.trim(), 16).map_err(|e| format!("bad code point {text:?}: {e}"))
}

/// A scalar value: the surrogates are not `char`s and have no row in any table.
fn is_scalar(code: u32) -> bool {
    char::from_u32(code).is_some()
}

/// General categories as sorted, merged ranges. `Cn` and `Cs` are left out: a code point in no
/// range is `Cn`, and a surrogate is not a `char`.
fn general_category(unicode_data: &str) -> Result<Vec<(u32, u32, String)>> {
    let mut rows: Vec<(u32, u32, String)> = Vec::new();
    let mut open: Option<u32> = None;
    for line in unicode_data.lines().filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split(';').collect();
        if fields.len() != 15 {
            return Err(format!("UnicodeData.txt: expected 15 fields in {line:?}"));
        }
        let code = hex(fields[0])?;
        let name = fields[1];
        let category = fields[2];
        if !CATEGORIES.contains(&category) {
            return Err(format!("UnicodeData.txt: unknown category {category:?}"));
        }
        let (first, last) = if name.ends_with(", First>") {
            open = Some(code);
            continue;
        } else if name.ends_with(", Last>") {
            (open.take().ok_or("a range ends that never began")?, code)
        } else {
            (code, code)
        };
        if category == "Cs" || category == "Cn" {
            continue;
        }
        if !is_scalar(first) || !is_scalar(last) {
            return Err(format!(
                "UnicodeData.txt: {first:04X}..{last:04X} is not scalar values"
            ));
        }
        rows.push((first, last, category.to_string()));
    }
    if open.is_some() {
        return Err("UnicodeData.txt: a range never ended".into());
    }
    rows.sort();
    merge(rows)
}

/// Every range of `property` in a PropList-style file, sorted and merged.
fn property(text: &str, property: &str) -> Result<Vec<(u32, u32, String)>> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let body = line.split('#').next().unwrap_or_default().trim();
        if body.is_empty() {
            continue;
        }
        let (range, name) = body
            .split_once(';')
            .ok_or_else(|| format!("bad property line {line:?}"))?;
        if name.trim() != property {
            continue;
        }
        let (first, last) = match range.split_once("..") {
            Some((a, b)) => (hex(a)?, hex(b)?),
            None => (hex(range)?, hex(range)?),
        };
        if first > last || !is_scalar(first) || !is_scalar(last) {
            return Err(format!("bad range in {line:?}"));
        }
        rows.push((first, last, String::new()));
    }
    if rows.is_empty() {
        return Err(format!("no {property} lines found"));
    }
    rows.sort();
    merge(rows)
}

/// Joins ranges that touch and carry the same value; refuses ranges that overlap.
fn merge(rows: Vec<(u32, u32, String)>) -> Result<Vec<(u32, u32, String)>> {
    let mut merged: Vec<(u32, u32, String)> = Vec::new();
    for (first, last, value) in rows {
        match merged.last_mut() {
            Some((_, prev_last, _)) if first <= *prev_last => {
                return Err(format!("overlapping ranges at {first:04X}"));
            }
            Some((_, prev_last, prev_value)) if *prev_last + 1 == first && *prev_value == value => {
                *prev_last = last;
            }
            _ => merged.push((first, last, value)),
        }
    }
    Ok(merged)
}

/// The full lowercase mapping of each code point that has one other than itself: the simple
/// mapping of UnicodeData.txt, overridden by the unconditional entries of SpecialCasing.txt.
/// Conditional entries (language or context) are left out.
fn lowercase(unicode_data: &str, special_casing: &str) -> Result<BTreeMap<u32, Vec<u32>>> {
    let mut map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in unicode_data.lines().filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split(';').collect();
        let simple = fields.get(13).copied().unwrap_or_default();
        if !simple.is_empty() {
            map.insert(hex(fields[0])?, vec![hex(simple)?]);
        }
    }
    for line in special_casing.lines() {
        let body = line.split('#').next().unwrap_or_default().trim();
        if body.is_empty() {
            continue;
        }
        let mut fields: Vec<&str> = body.split(';').map(str::trim).collect();
        while fields.last() == Some(&"") {
            fields.pop();
        }
        match fields.len() {
            4 => {}
            5 => continue, // has a condition
            _ => return Err(format!("SpecialCasing.txt: unexpected line {line:?}")),
        }
        let code = hex(fields[0])?;
        let lower = fields[1]
            .split_whitespace()
            .map(hex)
            .collect::<Result<Vec<u32>>>()?;
        if lower.is_empty() || lower.len() > 3 {
            return Err(format!(
                "SpecialCasing.txt: unexpected lowercase in {line:?}"
            ));
        }
        if lower == [code] {
            map.remove(&code);
        } else {
            map.insert(code, lower);
        }
    }
    for (code, target) in &map {
        if !is_scalar(*code) || !target.iter().all(|c| is_scalar(*c)) {
            return Err(format!("lowercase of {code:04X} is not scalar values"));
        }
    }
    Ok(map)
}

// ---------------------------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------------------------

fn ch(code: u32) -> String {
    format!("'\\u{{{code:04X}}}'")
}

fn render(
    version: (u8, u8, u8),
    categories: &[(u32, u32, String)],
    white_space: &[(u32, u32, String)],
    default_ignorable: &[(u32, u32, String)],
    lowercase: &BTreeMap<u32, Vec<u32>>,
) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "// @generated by unicode/generator from unicode/ucd (Unicode {}.{}.{}). Do not edit:",
        version.0, version.1, version.2
    );
    s.push_str("// change the generator or the source files and run it again.\n\n");
    s.push_str("use super::GeneralCategory::{self, *};\n\n");
    let _ = writeln!(
        s,
        "pub(super) const UNICODE_VERSION: (u8, u8, u8) = ({}, {}, {});\n",
        version.0, version.1, version.2
    );

    s.push_str(
        "/// General category by range, sorted and disjoint. A code point in no range is `Cn`.\n",
    );
    s.push_str("pub(super) static GENERAL_CATEGORY: &[(char, char, GeneralCategory)] = &[\n");
    for (first, last, category) in categories {
        let _ = writeln!(s, "    ({}, {}, {category}),", ch(*first), ch(*last));
    }
    s.push_str("];\n\n");

    for (name, doc, rows) in [
        ("WHITE_SPACE", "`White_Space`", white_space),
        (
            "DEFAULT_IGNORABLE",
            "`Default_Ignorable_Code_Point`",
            default_ignorable,
        ),
    ] {
        let _ = writeln!(s, "/// {doc} by range, sorted and disjoint.");
        let _ = writeln!(s, "pub(super) static {name}: &[(char, char)] = &[");
        for (first, last, _) in rows {
            let _ = writeln!(s, "    ({}, {}),", ch(*first), ch(*last));
        }
        s.push_str("];\n\n");
    }

    s.push_str(
        "/// Full lowercase of a code point whose lowercase is one other code point, sorted.\n",
    );
    s.push_str("pub(super) static LOWERCASE_ONE: &[(char, char)] = &[\n");
    for (code, target) in lowercase {
        if let [only] = target[..] {
            let _ = writeln!(s, "    ({}, {}),", ch(*code), ch(only));
        }
    }
    s.push_str("];\n\n");

    s.push_str(
        "/// Full lowercase of a code point whose lowercase is two or three code points, sorted.\n",
    );
    s.push_str("pub(super) static LOWERCASE_MANY: &[(char, &[char])] = &[\n");
    for (code, target) in lowercase {
        if target.len() > 1 {
            let chars: Vec<String> = target.iter().map(|c| ch(*c)).collect();
            let _ = writeln!(s, "    ({}, &[{}]),", ch(*code), chars.join(", "));
        }
    }
    s.push_str("];\n");
    s
}

// ---------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4), so the source files can be checked without another tool or crate
// ---------------------------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(add);
        }
    }
    h.iter().map(|word| format!("{word:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_answers() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// The committed tables are what the committed source files generate.
    #[test]
    fn committed_tables_are_current() {
        run(true).unwrap();
    }
}
