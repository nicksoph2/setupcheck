//! Strict allowlists for every value an app file can supply.
//!
//! An app file is data from outside. Anything from it that ends up as part of a
//! command (a package name, a version, a crate name) must pass one of these checks.
//! The install-command builder checks again before it builds a command.

/// Package names for winget, Homebrew, apt, dnf, pacman and crates.io.
/// Letters, digits and `. _ + - @ /` and `:` (apt architecture suffix), starting
/// with a letter or digit. No spaces, no quotes, no shell characters.
pub fn is_package_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    s.len() <= 100
        && !s.contains("..")
        && !s.contains("//")
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-' | '@' | '/' | ':')
        })
}

/// A winget package id (for example `OpenJS.NodeJS.LTS`): letters, digits, `.`, `-` and `+`.
pub fn is_winget_id(s: &str) -> bool {
    is_package_name(s)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// A plain Homebrew formula name (for example `node` or `node@20`). No `/`, so an
/// app file cannot bring in a third-party tap.
pub fn is_brew_name(s: &str) -> bool {
    is_package_name(s) && !s.contains('/') && !s.contains(':')
}

/// An apt package name, with an optional `:architecture` suffix. No `/`.
pub fn is_apt_name(s: &str) -> bool {
    is_package_name(s) && !s.contains('/')
}

/// A dnf or pacman package name. No `/` and no `:`.
pub fn is_dnf_or_pacman_name(s: &str) -> bool {
    is_package_name(s) && !s.contains('/') && !s.contains(':')
}

/// A crate or cargo package name, as used with `cargo -p` or `cargo install`.
pub fn is_crate_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A program name looked up on the system PATH (for example `node`).
/// Not a path: no slashes or backslashes.
pub fn is_program_name(s: &str) -> bool {
    is_crate_name(s) || {
        let mut chars = s.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
            && s.len() <= 64
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && !s.contains("..")
    }
}

/// A version written as 1, 1.2 or 1.2.3 (digits only).
pub fn is_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    !s.is_empty()
        && parts.len() <= 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 6 && p.chars().all(|c| c.is_ascii_digit()))
}

/// A Rust toolchain name the app file may pin: a version, or stable/beta/nightly.
pub fn is_toolchain(s: &str) -> bool {
    is_version(s) || matches!(s, "stable" | "beta" | "nightly")
}

/// A rustup component or target name (for example `clippy`, `wasm32-unknown-unknown`).
pub fn is_rustup_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Text shown to a person (names, descriptions). Any printable text, but no
/// control characters, which could change what a terminal shows.
pub fn is_display_text(s: &str, max_len: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max_len && !s.chars().any(|c| c.is_control())
}

fn is_github_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Any link to GitHub: `https://github.com/<owner>/<repo>` with an optional
/// further path of plain characters (for example `/issues` or `/blob/main/X.md`).
pub fn is_github_link(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://github.com/") else {
        return false;
    };
    let (path, fragment) = match rest.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (rest, None),
    };
    if let Some(f) = fragment {
        if !f
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return false;
        }
    }
    let segments: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    segments.len() >= 2 && s.len() <= 300 && segments.iter().all(|seg| is_github_segment(seg))
}

/// The owner and name from a repository link that is exactly
/// `https://github.com/<owner>/<repo>`.
pub fn github_repo_parts(s: &str) -> Option<(String, String)> {
    let rest = s.strip_prefix("https://github.com/")?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() || !is_github_segment(owner) || !is_github_segment(repo) {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

/// The name given to `--app`: a plain file name with no folders in it.
pub fn is_app_name(s: &str) -> bool {
    is_crate_name(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_refuse_shell_characters() {
        for good in [
            "libwebkit2gtk-4.1-dev",
            "OpenJS.NodeJS.LTS",
            "node@20",
            "g++",
            "libssl-dev:arm64",
            "homebrew/core/node",
        ] {
            assert!(is_package_name(good), "{good}");
        }
        for bad in [
            "", "-y", "a b", "a;rm", "a&&b", "$(x)", "`x`", "a|b", "a>b", "../x", "a\nb", "'a'",
            "\"a\"",
        ] {
            assert!(!is_package_name(bad), "{bad}");
        }
    }

    #[test]
    fn package_names_per_installer() {
        assert!(is_winget_id("OpenJS.NodeJS.LTS"));
        assert!(is_winget_id("Notepad++.Notepad++"));
        for bad in ["a/b", "a_b", "a@b", "a:b"] {
            assert!(!is_winget_id(bad), "{bad}");
        }
        assert!(is_brew_name("node@20"));
        assert!(is_brew_name("pkgconf"));
        assert!(!is_brew_name("someone/tap/node"));
        assert!(is_apt_name("libssl-dev:arm64"));
        assert!(!is_apt_name("a/b"));
        assert!(is_dnf_or_pacman_name("gtk3-devel"));
        assert!(!is_dnf_or_pacman_name("a:b"));
        assert!(!is_dnf_or_pacman_name("repo/pkg"));
    }

    #[test]
    fn versions_are_digits_and_dots_only() {
        assert!(is_version("1.95"));
        assert!(is_version("1.99.1"));
        assert!(is_version("20"));
        for bad in ["", "1..2", "1.2.3.4", "v1", "1.2-beta", " 1"] {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn github_links_must_be_https_github() {
        assert!(is_github_link("https://github.com/storytold/artcraft"));
        assert!(is_github_link(
            "https://github.com/storytold/artcraft/issues"
        ));
        assert!(is_github_link(
            "https://github.com/storytold/craft-contrib/blob/main/standards/claims.md"
        ));
        for bad in [
            "http://github.com/a/b",
            "https://gitlab.com/a/b",
            "https://github.com.evil.example/a/b",
            "https://github.com/a",
            "https://github.com/a/b?x=1",
            "https://github.com/../b",
            "https://user@github.com/a/b",
            "ssh://git@github.com/a/b",
        ] {
            assert!(!is_github_link(bad), "{bad}");
        }
    }

    #[test]
    fn repository_parts_need_exactly_owner_and_name() {
        assert_eq!(
            github_repo_parts("https://github.com/tangency-labs/solidcraft"),
            Some(("tangency-labs".into(), "solidcraft".into()))
        );
        assert_eq!(github_repo_parts("https://github.com/a/b/issues"), None);
        assert_eq!(github_repo_parts("https://example.com/a/b"), None);
    }

    #[test]
    fn display_text_refuses_control_characters() {
        assert!(is_display_text("A plain sentence.", 200));
        assert!(!is_display_text("red \u{1b}[31m text", 200));
        assert!(!is_display_text("   ", 200));
    }

    #[test]
    fn app_names_cannot_name_folders() {
        assert!(is_app_name("artcraft"));
        assert!(!is_app_name("../etc/passwd"));
        assert!(!is_app_name("a/b"));
    }
}
