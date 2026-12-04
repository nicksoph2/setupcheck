use crate::report::Report;

/// The JSON results file, for an AI assistant to read. Its shape is documented in the README.
pub fn render(report: &Report) -> String {
    serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use crate::appfile::{parse, SAMPLE};
    use crate::checks::{run_checks, Options};
    use crate::fake::FakeSystem;
    use crate::system::OsKind;

    #[test]
    fn json_has_the_documented_top_level_fields() {
        let s = FakeSystem::new(OsKind::Linux);
        let r = run_checks(&s, &parse(SAMPLE).unwrap(), &Options::default());
        let v: serde_json::Value = serde_json::from_str(&super::render(&r)).unwrap();
        for key in [
            "results_format",
            "checker_version",
            "checked_at",
            "ready",
            "headline",
            "counts",
            "app",
            "computer",
            "deep_check_ran",
            "groups",
        ] {
            assert!(v.get(key).is_some(), "missing {key}");
        }
        let item = &v["groups"][1]["items"][0];
        for key in ["id", "name", "why", "status", "found", "optional", "fix"] {
            assert!(item.get(key).is_some(), "item missing {key}");
        }
        assert_eq!(item["status"], "missing");
        assert_eq!(v["headline"], r.headline);
    }
}
