use std::collections::BTreeSet;
use std::path::Path;

use orihon::catalog::CatalogManifest;
use orihon::fixtures::load_fixture_corpus;
use orihon::preflight::validate_source;

#[test]
fn rust_preflight_matches_shared_fixture_expectations() {
    let fixture_root = Path::new("tests/fixtures");
    let catalog = CatalogManifest::from_embedded().expect("generated catalog");
    let fixtures = load_fixture_corpus(fixture_root).expect("shared fixtures");

    for fixture in fixtures {
        let diagnostics = validate_source(
            &fixture.source,
            &fixture.case.file,
            fixture.case.archetype,
            &catalog,
        );
        let actual_rules = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.rule.as_str())
            .collect::<BTreeSet<_>>();
        let expected_rules = fixture
            .case
            .rules
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();

        assert_eq!(
            diagnostics.is_empty(),
            fixture.case.valid,
            "fixture {} produced {diagnostics:#?}",
            fixture.case.name
        );
        assert_eq!(
            actual_rules, expected_rules,
            "fixture {} returned unexpected rules",
            fixture.case.name
        );
    }
}
