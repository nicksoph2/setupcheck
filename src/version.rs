//! Finding and comparing version numbers.

/// A version as up to three numbers. Missing parts count as 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches('v');
        let mut nums = [0u64; 3];
        let mut count = 0;
        for (i, part) in s.split('.').enumerate() {
            if i >= 3 {
                break;
            }
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                if i == 0 {
                    return None;
                }
                break;
            }
            nums[i] = digits.parse().ok()?;
            count += 1;
            if digits.len() != part.len() {
                break;
            }
        }
        (count > 0).then_some(Version(nums[0], nums[1], nums[2]))
    }

    /// The first thing that looks like a version (has at least one dot) in a
    /// tool's output, for example `rustc 1.97.0 (abc)` gives 1.97.0.
    pub fn find_in(text: &str) -> Option<Version> {
        for word in text.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
            let w = word.trim_start_matches('v');
            if w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.') {
                if let Some(v) = Version::parse(w) {
                    return Some(v);
                }
            }
        }
        None
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_versions_in_tool_output() {
        assert_eq!(
            Version::find_in("rustc 1.97.0 (2d8144b78 2026-07-07)"),
            Some(Version(1, 97, 0))
        );
        assert_eq!(Version::find_in("v24.13.0\n"), Some(Version(24, 13, 0)));
        assert_eq!(
            Version::find_in("git version 2.43.0.windows.1"),
            Some(Version(2, 43, 0))
        );
        assert_eq!(
            Version::find_in("tauri-cli 2.10.0"),
            Some(Version(2, 10, 0))
        );
        assert_eq!(
            Version::find_in("Microsoft Windows [Version 10.0.22631.4602]"),
            Some(Version(10, 0, 22631))
        );
        assert_eq!(Version::find_in("no version here"), None);
    }

    #[test]
    fn short_versions_compare_as_if_padded() {
        assert!(Version::parse("1.95").unwrap() <= Version::parse("1.95.0").unwrap());
        assert!(Version::parse("20").unwrap() <= Version::parse("24.13.0").unwrap());
        assert!(Version::parse("1.99.1").unwrap() > Version::parse("1.97.0").unwrap());
    }
}
