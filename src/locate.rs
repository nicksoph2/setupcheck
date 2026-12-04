//! Finding an app file: on disk by path or name, or over https from GitHub.

use crate::validate::is_app_name;
use std::path::{Path, PathBuf};

/// Folders searched for `--app <name>` and listed when run with no arguments:
/// an `apps/` folder beside the program, then `apps/` in the current folder,
/// then the current folder itself.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.join("apps"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("apps"));
        dirs.push(cwd);
    }
    dirs.dedup();
    dirs
}

pub fn find_app(name: &str, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    if !is_app_name(name) {
        return Err(format!(
            "\"{}\" is not an app name. Use the name of an app file without \".toml\", for example: setupcheck --app artcraft",
            name.escape_debug()
        ));
    }
    for d in dirs {
        let p = d.join(format!("{name}.toml"));
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(format!(
        "No app file called {name}.toml was found. Looked in: {}",
        dirs.iter()
            .map(|d| d.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

/// App files found in the search folders (the template is left out).
pub fn list_apps(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for d in dirs {
        let Ok(entries) = std::fs::read_dir(d) else {
            continue;
        };
        let mut here: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .filter(|p| {
                !p.file_stem()
                    .is_some_and(|s| s.eq_ignore_ascii_case("template"))
            })
            .filter(|p| !p.file_name().is_some_and(|s| s == "Cargo.toml"))
            .collect();
        here.sort();
        for p in here {
            if !found
                .iter()
                .any(|f: &PathBuf| f.file_name() == p.file_name())
            {
                found.push(p);
            }
        }
    }
    found
}

pub fn read_app_file(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path)
        .map_err(|_| format!("The app file {} could not be found.", path.display()))?;
    if meta.len() > 1_000_000 {
        return Err("The app file is too big to be an app file (over 1 MB).".into());
    }
    std::fs::read_to_string(path)
        .map_err(|_| format!("The app file {} could not be read as text.", path.display()))
}

pub const ALLOWED_HOSTS: [&str; 2] = ["github.com", "raw.githubusercontent.com"];

/// Split an https link into host and path, refusing anything but plain GitHub hosts.
pub fn checked_url(url: &str) -> Result<(String, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "The link must start with https://".to_string())?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let host = host.to_ascii_lowercase();
    if !ALLOWED_HOSTS.contains(&host.as_str()) {
        return Err(
            "App files can only be fetched from github.com or raw.githubusercontent.com.".into(),
        );
    }
    if path
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return Err("The link has characters that are not allowed in it.".into());
    }
    Ok((host, path.to_string()))
}

/// A github.com "blob" page link shows a web page, not the file. Turn it into
/// the link of the file itself.
pub fn raw_link(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.splitn(4, '/').collect();
        if parts.len() == 4 && parts[2] == "blob" {
            return format!(
                "https://raw.githubusercontent.com/{}/{}/{}",
                parts[0], parts[1], parts[3]
            );
        }
    }
    url.to_string()
}

/// The GitHub owner and repository a github.com or raw.githubusercontent.com link points into.
pub fn repo_of_link(url: &str) -> Option<(String, String)> {
    let (_, path) = checked_url(url).ok()?;
    let mut parts = path.trim_start_matches('/').split('/');
    let owner = parts.next().filter(|p| !p.is_empty())?;
    let repo = parts.next().filter(|p| !p.is_empty())?;
    Some((owner.to_string(), repo.to_string()))
}

/// A warning when an app file fetched from `url` does not come from the app's own
/// repository (the one its `links.repository` names). `None` when it does.
pub fn link_warning(url: &str, app: &crate::appfile::AppFile) -> Option<String> {
    let (owner, repo) = app.repo_parts();
    let same = repo_of_link(url)
        .is_some_and(|(o, r)| o.eq_ignore_ascii_case(&owner) && r.eq_ignore_ascii_case(&repo));
    (!same).then(|| {
        format!(
            "This app file does not come from {}'s own project on GitHub (its \"repository\", {owner}/{repo}). It was fetched from {url}. Only use it if you trust where it came from.",
            app.app.name
        )
    })
}

/// Fetch an app file over https from GitHub. Redirects are followed only to
/// the same GitHub hosts. Returns the file and the link it finally came from.
pub fn fetch(url: &str) -> Result<(String, String), String> {
    let mut url = raw_link(url);
    checked_url(&url)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .into();
    for _ in 0..5 {
        let mut resp = agent
            .get(&url)
            .call()
            .map_err(|e| format!("The app file could not be downloaded: {e}"))?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            let next = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or("GitHub sent a redirect without a destination.")?
                .to_string();
            checked_url(&next)
                .map_err(|e| format!("The link redirects somewhere not allowed. {e}"))?;
            url = next;
            continue;
        }
        if status != 200 {
            return Err(format!(
                "The app file could not be downloaded (GitHub answered {status})."
            ));
        }
        let text = resp
            .body_mut()
            .with_config()
            .limit(1_000_000)
            .read_to_string()
            .map_err(|e| format!("The app file could not be read: {e}"))?;
        return Ok((text, url));
    }
    Err("The link redirected too many times.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_hosts_over_https() {
        assert!(checked_url("https://raw.githubusercontent.com/a/b/main/app.toml").is_ok());
        assert!(checked_url("https://github.com/a/b/raw/main/app.toml").is_ok());
        for bad in [
            "http://github.com/a/b",
            "https://evil.example/a.toml",
            "https://github.com.evil.example/a.toml",
            "https://user@github.com/a",
            "https://github.com:8443/a",
            "file:///etc/passwd",
        ] {
            assert!(checked_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn warning_only_for_links_outside_the_app_repository() {
        let app = crate::appfile::parse(crate::appfile::SAMPLE).unwrap(); // github.com/example/demo
        assert_eq!(
            link_warning(
                "https://raw.githubusercontent.com/example/demo/main/app.toml",
                &app
            ),
            None
        );
        assert_eq!(
            link_warning("https://github.com/Example/Demo/raw/main/app.toml", &app),
            None
        );
        assert!(link_warning(
            "https://raw.githubusercontent.com/someone/demo/main/app.toml",
            &app
        )
        .is_some());
        assert!(link_warning(
            "https://raw.githubusercontent.com/example/other/main/app.toml",
            &app
        )
        .is_some());
        assert!(link_warning("https://gist.github.com/x", &app).is_some());
    }

    #[test]
    fn blob_links_become_raw_links() {
        assert_eq!(
            raw_link("https://github.com/o/r/blob/main/apps/x.toml"),
            "https://raw.githubusercontent.com/o/r/main/apps/x.toml"
        );
        assert_eq!(
            raw_link("https://raw.githubusercontent.com/o/r/main/x.toml"),
            "https://raw.githubusercontent.com/o/r/main/x.toml"
        );
    }

    #[test]
    fn app_names_with_folders_are_refused() {
        assert!(find_app("../secret", &[]).is_err());
        assert!(find_app("nothing-here", &[])
            .unwrap_err()
            .contains("nothing-here.toml"));
    }
}
