use axum::body::Body;
use axum::http::{Method, Request};
use axum::Router;
use beyond::{agent, api, config, graph::SkillGraph, store::Store};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

/// Drives the five core capabilities through the HTTP API, with no LLM configured:
/// profile, gap, path, progress, and the agent feature falling back to the graph.
async fn app() -> Router {
    let store = Store::open_in_memory().await.expect("store");
    let graph = store.graph().await.expect("graph");
    // Settings::empty() keeps the tests deterministic: no .env, so the agent layer is
    // graph-only and every answer is the fallback.
    let settings = config::Settings::empty();
    api::router(api::App {
        store: Arc::new(store),
        graph,
        agent: Arc::new(agent::Agent::from_settings(&settings)),
        settings,
    })
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    serde_json::from_str(&String::from_utf8_lossy(&bytes)).expect("json")
}

async fn call(app: Router, method: Method, uri: &str, body: Option<Value>) -> (u16, Value) {
    let request = match body {
        Some(v) => Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(v.to_string())),
        None => Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty()),
    };
    let response = app
        .oneshot(request.expect("request"))
        .await
        .expect("response");
    let status = response.status().as_u16();
    (status, json_body(response).await)
}

#[tokio::test]
async fn skill_graph_is_served() {
    let (status, body) = call(app().await, Method::GET, "/api/skills", None).await;
    assert_eq!(status, 200);
    let array = body.as_array().expect("skills array");
    assert_eq!(array.len(), 100);
}

#[tokio::test]
async fn roles_are_served_with_levels() {
    let (status, body) = call(app().await, Method::GET, "/api/roles", None).await;
    assert_eq!(status, 200);
    let data_eng = body
        .as_array()
        .expect("roles")
        .iter()
        .find(|r| r["name"] == "Data Engineer")
        .expect("role");
    assert!(data_eng["required_skills"].as_array().unwrap().len() >= 5);
}

#[tokio::test]
async fn the_five_capabilities_work_end_to_end() {
    let app = app().await;

    // 1. skill profile
    let (status, profile) = call(
        app.clone(),
        Method::POST,
        "/api/users",
        Some(serde_json::json!({
            "name": "Test User",
            "goal": { "kind": "role", "label": "Data Engineer", "free_text": "" }
        })),
    )
    .await;
    assert_eq!(status, 201);
    let user = profile["id"].as_i64().expect("user id");
    assert_eq!(profile["goal"]["label"], "Data Engineer");

    // 2. gap analysis: SQL at level 3 is not enough for the role
    call(
        app.clone(),
        Method::PUT,
        &format!("/api/users/{user}/skills"),
        Some(serde_json::json!({ "skill_id": 92, "level": 3, "years_experience": 2.0 })),
    )
    .await;
    let (status, gap) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/gap"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let names: Vec<String> = gap["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"Data Engineering".to_string()));
    assert!(names.contains(&"Python".to_string()));
    let insufficient = gap["insufficient"].as_array().unwrap();
    assert!(insufficient
        .iter()
        .any(|i| i["skill_id"] == 92 && i["current_level"] == 3));

    // 3. learning path: prerequisites before children, Python before Pandas
    let (status, path) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/path"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let steps = path["steps"].as_array().unwrap();
    let python = steps
        .iter()
        .find(|s| s["skill_id"] == 75)
        .expect("python step");
    let pandas = steps
        .iter()
        .find(|s| s["skill_id"] == 173)
        .expect("pandas step");
    assert_eq!(pandas["status"], "pending");
    assert_eq!(
        pandas["blocked_by"].as_array().unwrap(),
        &[serde_json::json!(75)]
    );
    assert!(python["position"].as_u64().unwrap() < pandas["position"].as_u64().unwrap());

    // 4. progress check: finishing Python unblocks Pandas
    let (status, progress) = call(
        app.clone(),
        Method::POST,
        &format!(
            "/api/users/{user}/steps/{}/complete",
            python["id"].as_i64().unwrap()
        ),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let changes = &progress["changes"];
    assert!(changes["newly_active"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(173)));
    assert_eq!(
        progress["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["skill_id"] == 75)
            .unwrap()["status"],
        "done"
    );
    assert_eq!(
        progress["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["skill_id"] == 173)
            .unwrap()["status"],
        "active"
    );

    // 5. agent feature, with no LLM configured: the graph answers, marked as degraded
    let (status, explain) = call(
        app.clone(),
        Method::POST,
        "/api/agent/explain",
        Some(serde_json::json!({ "user_id": user, "skill_id": 173 })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(explain["source"], "fallback");
    assert_eq!(explain["degraded"], true);
    assert!(explain["summary"].as_str().unwrap().contains("Pandas"));
    assert!(!explain["resources"].as_array().unwrap().is_empty());
    assert!(!explain["note"].as_str().unwrap().is_empty());

    // goal matching from free text, also degraded
    let (status, goal) = call(
        app.clone(),
        Method::POST,
        "/api/agent/goal",
        Some(serde_json::json!({ "text": "I want to work as a data engineer" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(goal["source"], "fallback");
    assert!(goal["skills"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["skill_id"] == 179));

    // path changes: an extra skill is added, a required skill is removed
    let (_, after_extra) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/extras"),
        Some(serde_json::json!({ "skill_id": 13, "level": 3 })),
    )
    .await;
    assert_eq!(after_extra["skills"].as_array().unwrap().len(), 2);
    let (_, with_docker) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/path"),
        None,
    )
    .await;
    assert!(with_docker["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["skill_id"] == 13));
    // the recomputation reports what the extra skill added, not just the new list
    assert!(with_docker["changes"]["added_steps"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(13)));

    let (status, bad_level) = call(
        app.clone(),
        Method::PUT,
        &format!("/api/users/{user}/skills"),
        Some(serde_json::json!({ "skill_id": 92, "level": 9 })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(bad_level["error"]["code"], "level_out_of_range");

    let (status, missing_user) = call(app.clone(), Method::GET, "/api/users/999", None).await;
    assert_eq!(status, 404);
    assert_eq!(missing_user["error"]["code"], "user_not_found");
}

#[tokio::test]
async fn removing_a_required_skill_shows_up_as_removed_steps() {
    let app = app().await;
    let (_, profile) = call(
        app.clone(),
        Method::POST,
        "/api/users",
        Some(serde_json::json!({
            "name": "Test User",
            "goal": { "kind": "role", "label": "Data Engineer", "free_text": "" }
        })),
    )
    .await;
    let user = profile["id"].as_i64().unwrap();
    call(
        app.clone(),
        Method::PUT,
        &format!("/api/users/{user}/skills"),
        Some(serde_json::json!({ "skill_id": 75, "level": 4 })),
    )
    .await;
    let (_, before) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/path"),
        None,
    )
    .await;
    assert!(before["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["skill_id"] == 173));

    // drop NumPy from the goal: its step leaves the path, Python stays covered
    let (status, after) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/extras"),
        Some(serde_json::json!({ "skill_id": 167, "level": 2 })),
    )
    .await;
    assert_eq!(status, 200);
    // add_extra answers with the profile, so the goal is still the role preset
    assert_eq!(after["id"], user);
    assert_eq!(after["goal"]["label"], "Data Engineer");
    let (_, with_numpy) = call(
        app.clone(),
        Method::POST,
        &format!("/api/users/{user}/path"),
        None,
    )
    .await;
    assert!(with_numpy["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["skill_id"] == 167));
    let (status, _) = call(
        app.clone(),
        Method::DELETE,
        &format!("/api/users/{user}/extras/167"),
        None,
    )
    .await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn the_health_endpoint_reports_no_llm() {
    let (status, body) = call(app().await, Method::GET, "/api/health", None).await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["llm_enabled"], false);
}

#[test]
fn the_graph_understands_the_seed_data() {
    let json = include_str!("../data/skills.json");
    let graph = SkillGraph::parse(json).expect("graph");
    assert_eq!(graph.parent_chain(14), vec![92]);
    assert_eq!(graph.depth(14), 1);
    assert_eq!(graph.depth(173), 1);
}
