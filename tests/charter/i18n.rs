use std::fs;

use crate::json::{self, Json};
use crate::scan::{self, Role};

#[test]
fn user_facing_strings_have_japanese() {
    let root = scan::repo_root();
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    let problems = catalog_problems(&en, &ja);
    assert!(
        problems.is_empty(),
        "user-facing string catalog: {problems:?}"
    );

    let allow = scan::allowlist_entries(
        &fs::read_to_string(root.join("src/network/allowlist.txt")).unwrap(),
    );
    let found = scan::scan_src_tree(&root, &allow).unwrap();
    assert!(
        found.user_facing_literals.is_empty(),
        "user-facing literal in product source (put it in i18n/ and add Japanese): {:?}",
        found.user_facing_literals
    );

    assert!(catalog_problems("{}", "{}").is_empty());
    assert!(
        !catalog_problems(r#"{"greet":{"text":"Hello"}}"#, "{}").is_empty(),
        "English without Japanese must fail"
    );
    assert!(
        !catalog_problems(
            r#"{"greet":{"text":"Hello"}}"#,
            r#"{"greet":{"text":"   ","native_speaker_check":"pending"}}"#
        )
        .is_empty(),
        "blank Japanese must fail"
    );
    assert!(
        !catalog_problems(
            r#"{"greet":{"text":"Hello"}}"#,
            r#"{"greet":{"text":"こんにちは"}}"#
        )
        .is_empty(),
        "Japanese without a native-speaker mark must fail"
    );
    assert!(
        !catalog_problems(
            r#"{"greet":{"text":"Hello"}}"#,
            r#"{"greet":{"text":"こんにちは","native_speaker_check":"nope"}}"#
        )
        .is_empty(),
        "an unknown native-speaker mark must fail"
    );
    assert!(
        catalog_problems(
            r#"{"greet":{"text":"Hello"}}"#,
            r#"{"greet":{"text":"こんにちは","native_speaker_check":"pending"}}"#
        )
        .is_empty(),
        "pending is a real mark, not an approval"
    );
    assert!(catalog_problems(
        r#"{"greet":{"text":"Hello"}}"#,
        r#"{"greet":{"text":"こんにちは","native_speaker_check":"checked"}}"#
    )
    .is_empty());
    assert!(!catalog_problems(
        r#"{"greet":{"text":"Hello","extra":"no"}}"#,
        r#"{"greet":{"text":"こんにちは","native_speaker_check":"pending"}}"#
    )
    .is_empty());
    assert!(json::parse("[]").is_err());
    assert!(json::parse("{\"a\":1}").is_err());
    assert!(json::parse("{} trailing").is_err());

    let sentence = "fn shown() { let _ = \"Hello user\"; }\n";
    let literals = scan::scan_source(sentence, Role::Outside, &[]).unwrap();
    assert!(literals
        .user_facing_literals
        .iter()
        .any(|text| text == "Hello user"));
    let word = "fn shown() { let _ = \"Cancel\"; }\n";
    let label = scan::scan_source(word, Role::Outside, &[]).unwrap();
    assert!(
        label
            .user_facing_literals
            .iter()
            .any(|text| text == "Cancel"),
        "{label:?}"
    );
    let japanese = "fn shown() { let _ = \"こんにちは\"; }\n";
    let kana = scan::scan_source(japanese, Role::Outside, &[]).unwrap();
    assert!(!kana.user_facing_literals.is_empty(), "{kana:?}");
    let shouted = "fn shown() { println!(\"Hello user\"); }\n";
    let macro_lit = scan::scan_source(shouted, Role::Outside, &[]).unwrap();
    assert!(
        macro_lit
            .user_facing_literals
            .iter()
            .any(|text| text == "Hello user"),
        "{macro_lit:?}"
    );
}

fn catalog_problems(en_text: &str, ja_text: &str) -> Vec<String> {
    let en = match json::parse(en_text) {
        Ok(value) => value,
        Err(err) => return vec![format!("en.json: {err}")],
    };
    let ja = match json::parse(ja_text) {
        Ok(value) => value,
        Err(err) => return vec![format!("ja.json: {err}")],
    };
    let mut problems = Vec::new();
    let Json::Object(en_map) = en else {
        problems.push("en.json must be an object".into());
        return problems;
    };
    let Json::Object(ja_map) = ja else {
        problems.push("ja.json must be an object".into());
        return problems;
    };
    if en_map.keys().collect::<Vec<_>>() != ja_map.keys().collect::<Vec<_>>() {
        problems.push("English keys and Japanese keys differ".into());
    }
    for (key, value) in &en_map {
        match string_field(value, "text") {
            Ok(_) => {}
            Err(err) => problems.push(format!("en {key}: {err}")),
        }
        if value_keys(value).into_iter().any(|field| field != "text") {
            problems.push(format!("en {key}: only a text field belongs here"));
        }
    }
    for (key, value) in &ja_map {
        match string_field(value, "text") {
            Ok(_) => {}
            Err(err) => problems.push(format!("ja {key}: {err}")),
        }
        match string_field(value, "native_speaker_check") {
            Ok(mark) if mark == "pending" || mark == "checked" => {}
            Ok(mark) => problems.push(format!(
                "ja {key}: native_speaker_check must be pending or checked, found {mark}"
            )),
            Err(err) => problems.push(format!("ja {key}: {err}")),
        }
        if value_keys(value)
            .into_iter()
            .any(|field| field != "text" && field != "native_speaker_check")
        {
            problems.push(format!("ja {key}: unexpected field"));
        }
    }
    problems
}

fn string_field(value: &Json, field: &str) -> Result<String, String> {
    let Json::Object(map) = value else {
        return Err("expected an object".into());
    };
    match map.get(field) {
        Some(Json::String(text)) if !text.trim().is_empty() => Ok(text.clone()),
        Some(Json::String(_)) => Err(format!("{field} is blank")),
        Some(_) => Err(format!("{field} must be a string")),
        None => Err(format!("missing {field}")),
    }
}

fn value_keys(value: &Json) -> Vec<&str> {
    match value {
        Json::Object(map) => map.keys().map(String::as_str).collect(),
        Json::String(_) => Vec::new(),
    }
}
