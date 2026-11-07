//! Ownership authorization — the security boundary, tested without AWS.
use api_authz::gm_only_reason;
use serde_json::json;
use sheet_model::Action;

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

#[test]
fn structure_is_the_dms_ledger_and_spending_is_the_players() {
    for gated in [
        Action::Revive,
        Action::SetSlots { spell_slots: vec![], pact: None },
        Action::SetCounters(vec![]),
        Action::SetVitals { max_hp: 10, class_line: None },
        Action::SetName("Sparkly".into()),
    ] {
        assert!(gm_only_reason(&gated).is_some(), "{gated:?} must be GM-only");
    }
    for open in [
        Action::Damage(3),
        Action::Heal(3),
        Action::ToggleSlot(0),
        Action::LongRest,
        Action::AddCondition("prone".into()),
        Action::Roll { name: "Dagger".into(), total: 7, detail: "d20 4 +3".into() },
        Action::SpendCounter { name: "Rage".into(), n: 1 },
    ] {
        assert!(gm_only_reason(&open).is_none(), "{open:?} is ownership-gated only");
    }
}

#[test]
fn the_feed_label_never_carries_an_email_address() {
    let mut v = json!({ "sub": "abc", "cognito:groups": ["player"], "email": "ruby@example.com" });
    let c: api_authz::Claims = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(c.who(), "ruby", "no slug: the local part");
    assert_eq!(c.identity(), "ruby@example.com", "audit keeps the address");
    v["custom:characterSlug"] = json!("ruby");
    let c: api_authz::Claims = serde_json::from_value(v).unwrap();
    assert_eq!(c.who(), "ruby");
    let c = claims(&["player"], None);
    assert_eq!(c.who(), "abc", "nothing else: the subject");
}
