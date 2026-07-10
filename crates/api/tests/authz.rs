//! Ownership authorization — the security boundary, tested without AWS.
use serde_json::json;

fn claims(groups: &[&str], slug: Option<&str>) -> api_authz::Claims {
    let mut v = json!({ "sub": "abc", "cognito:groups": groups });
    if let Some(s) = slug { v["custom:characterSlug"] = json!(s); }
    serde_json::from_value(v).unwrap()
}

#[test]
fn player_touches_only_own() {
    let c = claims(&["player"], Some("doom"));
    assert!(c.may_touch("doom"));
    assert!(!c.may_touch("radek"));
    assert!(!c.is_gm());
}

#[test]
fn gm_touches_anyone() {
    let c = claims(&["gm", "player"], Some("radek"));
    assert!(c.is_gm());
    for s in ["doom", "gloomy", "grozz", "hiram", "radek"] {
        assert!(c.may_touch(s));
    }
}

#[test]
fn no_slug_no_touch() {
    let c = claims(&["player"], None);
    assert!(!c.may_touch("doom"));
}
