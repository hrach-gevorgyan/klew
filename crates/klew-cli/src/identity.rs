//! Content hashing, so a report can say which code it describes.
//!
//! **What this is worth.** The hash detects change — accidental or deliberate
//! — and lets two reports be compared for "was this the same code?". It is
//! FNV-1a, which is not a cryptographic hash: someone who wants to produce a
//! different file with the same value can. It is therefore evidence that the
//! code moved, not a tamper-proof seal.
//!
//! That distinction is stated in the report rather than glossed, because a
//! regulated-industry tool that overclaims its own guarantees is worse than
//! one that claims nothing. Upgrading to SHA-256 means taking a dependency,
//! which is a decision for the project owner (`CLAUDE.md`), and the algorithm
//! travels in the report as `hash_algorithm` so the change would be visible
//! rather than silent.

/// Names the algorithm in the report. Changing the algorithm must change this.
pub const ALGORITHM: &str = "fnv1a-64";

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x1000_0000_01b3;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = OFFSET;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// Hash of one file's bytes, as read from disk.
///
/// Hashes raw bytes rather than decoded text: a file that changes encoding has
/// changed, and a reader comparing two reports should be told so.
pub fn content_hash(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a(bytes))
}

/// One value standing for the whole scanned codebase.
///
/// Built from `path + hash` pairs sorted by path, so it is stable regardless of
/// the order files were discovered in, and so a *renamed* file changes the
/// identity even when its contents did not.
pub fn code_identity(files: &[(String, String)]) -> String {
    let mut sorted: Vec<&(String, String)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));

    let mut joined = String::new();
    for (path, hash) in sorted {
        joined.push_str(path);
        joined.push('\0');
        joined.push_str(hash);
        joined.push('\n');
    }
    format!("{:016x}", fnv1a(joined.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytes_always_hash_the_same() {
        assert_eq!(
            content_hash(b"data work.x; set y; run;"),
            content_hash(b"data work.x; set y; run;")
        );
    }

    #[test]
    fn one_changed_byte_changes_the_hash() {
        // The whole point: an edit anywhere must be visible.
        assert_ne!(content_hash(b"if aval > 5;"), content_hash(b"if aval > 6;"));
    }

    #[test]
    fn whitespace_is_not_ignored() {
        // A reformat is a change to the file. Klew must not quietly claim two
        // differently-formatted files are the same code.
        assert_ne!(content_hash(b"set  x;"), content_hash(b"set x;"));
    }

    #[test]
    fn an_empty_file_hashes_without_panicking() {
        assert_eq!(content_hash(b"").len(), 16);
    }

    #[test]
    fn code_identity_ignores_discovery_order() {
        let a = vec![
            ("a.sas".to_string(), "1111".to_string()),
            ("b.sas".to_string(), "2222".to_string()),
        ];
        let b = vec![
            ("b.sas".to_string(), "2222".to_string()),
            ("a.sas".to_string(), "1111".to_string()),
        ];
        assert_eq!(code_identity(&a), code_identity(&b));
    }

    #[test]
    fn renaming_a_file_changes_the_identity() {
        // Same contents, different name, is a different codebase — and on a
        // study where programs run in filename order it is a different result.
        let before = vec![("01_dm.sas".to_string(), "abcd".to_string())];
        let after = vec![("02_dm.sas".to_string(), "abcd".to_string())];
        assert_ne!(code_identity(&before), code_identity(&after));
    }

    #[test]
    fn editing_any_file_changes_the_identity() {
        let before = vec![
            ("a.sas".to_string(), "1111".to_string()),
            ("b.sas".to_string(), "2222".to_string()),
        ];
        let after = vec![
            ("a.sas".to_string(), "1111".to_string()),
            ("b.sas".to_string(), "9999".to_string()),
        ];
        assert_ne!(code_identity(&before), code_identity(&after));
    }

    #[test]
    fn a_removed_file_changes_the_identity() {
        let before = vec![
            ("a.sas".to_string(), "1111".to_string()),
            ("b.sas".to_string(), "2222".to_string()),
        ];
        let after = vec![("a.sas".to_string(), "1111".to_string())];
        assert_ne!(code_identity(&before), code_identity(&after));
    }

    #[test]
    fn the_separator_stops_a_path_and_hash_running_together() {
        // Without a delimiter, ("ab", "cd") and ("abc", "d") would collide and
        // two different codebases would claim the same identity.
        let one = vec![("ab".to_string(), "cd".to_string())];
        let two = vec![("abc".to_string(), "d".to_string())];
        assert_ne!(code_identity(&one), code_identity(&two));
    }
}
