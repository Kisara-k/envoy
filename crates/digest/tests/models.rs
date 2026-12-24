//! AC29: the tasks, their presets and where the choice of model is kept, on a temporary shared
//! folder with keys held in memory.

mod support;

use std::sync::Arc;

use envoy_digest::ai::{ASSISTANT, BRIEF, JUDGE, JUDGE_MAIL, Library, Model, form_request};
use envoy_digest::{KeyStatus, Settings};
use serde_json::{Value, json};

fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::with(dir.path().to_path_buf(), Arc::new(support::Keys::default()));
    (dir, library)
}

async fn get(library: &Library) -> Value {
    library.ui("get", json!({})).await.unwrap()
}

#[tokio::test]
async fn the_four_tasks_are_registered_at_their_starting_presets() {
    let (dir, library) = library();
    assert!(dir.path().join("models/models.json").is_file());
    let page = get(&library).await;
    for (task, name, preset, need) in [
        (JUDGE, "Judge items", "quick", "schema"),
        (JUDGE_MAIL, "Judge mail and messages", "quick", "schema"),
        (BRIEF, "Write the brief", "deep", "schema"),
        (ASSISTANT, "Assistant", "standard", "tools"),
    ] {
        let found = &page["tasks"][task];
        assert_eq!((found["app"].as_str(), found["name"].as_str()), (Some("envoy"), Some(name)));
        assert_eq!((found["starts_at"].as_str(), found["preset"].as_str()), (Some(preset), Some(preset)));
        assert_eq!(found["needs"], json!([need]));
    }
    assert_eq!(page["tasks"].as_object().unwrap().len(), 4);
}

#[tokio::test]
async fn a_task_without_a_model_says_so() {
    let (_dir, library) = library();
    let error = library.resolve(JUDGE).unwrap_err();
    assert_eq!((error.kind(), error.to_string().as_str()), ("no_model", "No model is chosen for Judge items."));
    let request = form_request("s".into(), "u".into(), json!({ "type": "object" }));
    assert_eq!(library.answer(BRIEF, request).await.unwrap_err().kind(), "no_model");
}

#[tokio::test]
async fn a_task_takes_any_preset_and_returns_to_its_own_when_that_one_is_deleted() {
    let (dir, library) = library();
    let added = library
        .ui("save_preset", json!({ "name": "Careful", "provider": "ollama", "model": "m", "reasoning": null }))
        .await
        .unwrap();
    let id = added["id"].as_str().unwrap().to_string();
    for task in [JUDGE, JUDGE_MAIL, BRIEF, ASSISTANT] {
        library.ui("set_task", json!({ "task": task, "preset": id })).await.unwrap();
    }
    let on = library.resolve(BRIEF).unwrap();
    assert_eq!((on.preset.as_str(), on.model.as_str()), (id.as_str(), "m"));

    // A second start registers again and keeps the choice.
    let again = Library::with(dir.path().to_path_buf(), Arc::new(support::Keys::default()));
    assert_eq!(again.resolve(JUDGE).unwrap().preset, id);

    let gone = library.ui("delete_preset", json!({ "id": id })).await.unwrap();
    assert_eq!(gone["reset_tasks"].as_array().unwrap().len(), 4);
    let page = get(&library).await;
    let preset = |task: &str| page["tasks"][task]["preset"].as_str().unwrap().to_string();
    assert_eq!(
        [preset(JUDGE), preset(JUDGE_MAIL), preset(BRIEF), preset(ASSISTANT)],
        ["quick", "quick", "deep", "standard"]
    );
}

#[test]
fn envoy_keeps_no_model_setting_key_or_price_of_its_own() {
    let names = |value: Value| {
        let mut names: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        names.sort();
        names
    };
    let settings = names(serde_json::to_value(Settings::default()).unwrap());
    let keys = names(serde_json::to_value(KeyStatus::default()).unwrap());
    for name in settings.iter().chain(&keys) {
        let name = name.to_lowercase();
        for word in ["model", "engine", "endpoint", "anthropic", "price", "cost"] {
            assert!(!name.contains(word), "{name}");
        }
    }
    assert_eq!(keys, ["reddit", "x"]);
    // Settings saved before are read, and their model fields dropped at the next save.
    let older: Settings =
        serde_json::from_str(r#"{"profile":"Mine.","engine":"anthropic","judgeModel":"m","endpoint":"e"}"#).unwrap();
    assert_eq!(older.profile, "Mine.");
    assert!(!serde_json::to_string(&older).unwrap().contains("judgeModel"));
}

#[tokio::test]
async fn a_service_given_no_model_does_everything_that_needs_none() {
    let w = support::world();
    let digest = envoy_digest::DigestService::open(envoy_digest::Config {
        data_dir: w.dir.path().to_path_buf(),
        endpoints: w.fake.endpoints(),
        secrets: w.secrets.clone(),
        mail: w.mail.clone(),
        whatsapp: w.whatsapp.clone(),
        host: Arc::new(envoy_digest::NoHost),
        log: Arc::new(envoy_digest::NoLog::default()),
    })
    .unwrap();
    let overview = digest.overview().unwrap();
    assert!(!overview.model_ready);
    assert_eq!(overview.model_problem.as_deref(), Some("No model is chosen for Judge items."));
    assert!(digest.list_sources().unwrap().is_empty());
}
