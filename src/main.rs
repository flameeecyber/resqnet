mod matcher;
mod model;
mod store;
mod triage;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use clap::Parser;
use model::{CreateRequestInput, CreateResourceInput, DashboardStats, HelpRequest, MatchResult, Resource, RequestStatus};
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(name = "resqnet")]
#[command(about = "ResQNet - Offline AI-powered crisis triage and resource matching engine")]
struct Args {
    /// Address to bind to
    #[arg(long, default_value = "0.0.0.0:8080")]
    addr: String,
    /// Seed demo resources on startup (only when no snapshot data is loaded)
    #[arg(long, default_value_t = true)]
    seed: bool,
    /// Path to JSON snapshot file for local persistence (offline-friendly)
    #[arg(long, default_value = "resqnet-data.json")]
    snapshot: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "resqnet=info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let args = Args::parse();
    let snapshot_path = PathBuf::from(&args.snapshot);
    let state = store::AppState::new(Some(snapshot_path.clone()));

    let loaded = state.load_snapshot().await.unwrap_or(false);
    if loaded {
        tracing::info!("Loaded snapshot from {}", snapshot_path.display());
    } else if args.seed {
        state.seed_demo().await;
        state.persist().await;
        tracing::info!("Seeded demo data");
    }

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/stats", get(get_stats))
        .route("/api/requests", get(list_requests).post(create_request))
        .route("/api/requests/:id", get(get_request))
        .route("/api/requests/:id/resolve", post(resolve_request))
        .route("/api/resources", get(list_resources).post(create_resource))
        .route("/api/match", post(run_match))
        .route("/api/triage", post(triage_preview))
        .route("/api/export", get(export_snapshot))
        .route("/api/demo/seed", post(seed_demo_requests))
        .nest_service("/", ServeDir::new("static").append_index_html_on_directories(true))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = args.addr.parse().expect("invalid --addr");
    tracing::info!("ResQNet running on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> &'static str {
    "ok"
}

async fn get_stats(State(state): State<store::AppState>) -> Json<DashboardStats> {
    Json(state.stats().await)
}

async fn list_requests(State(state): State<store::AppState>) -> Json<Vec<HelpRequest>> {
    Json(state.list_requests().await)
}

async fn get_request(State(state): State<store::AppState>, Path(id): Path<Uuid>) -> Result<Json<HelpRequest>, StatusCode> {
    state.get_request(id).await.map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn create_request(
    State(state): State<store::AppState>,
    Json(input): Json<CreateRequestInput>,
) -> (StatusCode, Json<HelpRequest>) {
    let analysis = triage::analyze(&input.description, input.people_count.unwrap_or(1));
    let now = chrono::Utc::now();
    let req = HelpRequest {
        id: Uuid::new_v4(),
        name: input.name,
        contact: input.contact,
        description: input.description,
        location: input.location,
        people_count: input.people_count.unwrap_or(1),
        category: analysis.category,
        category_confidence: analysis.confidence,
        urgency: analysis.urgency,
        priority_score: analysis.priority_score,
        matched_resource_id: None,
        matched_resource_name: None,
        match_distance_km: None,
        match_reason: None,
        status: RequestStatus::Pending,
        created_at: now,
        updated_at: now,
    };
    let saved = state.add_request(req).await;
    (StatusCode::CREATED, Json(saved))
}

async fn resolve_request(State(state): State<store::AppState>, Path(id): Path<Uuid>) -> Result<Json<HelpRequest>, StatusCode> {
    state.resolve_request(id).await.map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn list_resources(State(state): State<store::AppState>) -> Json<Vec<Resource>> {
    Json(state.list_resources().await)
}

async fn create_resource(
    State(state): State<store::AppState>,
    Json(input): Json<CreateResourceInput>,
) -> (StatusCode, Json<Resource>) {
    let res = Resource {
        id: Uuid::new_v4(),
        name: input.name,
        kind: input.kind,
        location: input.location,
        capacity: input.capacity,
        available: input.available.unwrap_or(input.capacity),
        contact: input.contact,
        notes: input.notes,
    };
    let saved = state.add_resource(res).await;
    (StatusCode::CREATED, Json(saved))
}

async fn run_match(State(state): State<store::AppState>) -> Json<Vec<MatchResult>> {
    Json(state.run_matching().await)
}

#[derive(serde::Deserialize)]
struct TriagePreviewInput {
    description: String,
    people_count: Option<u32>,
}

async fn triage_preview(Json(input): Json<TriagePreviewInput>) -> Json<model::TriageAnalysis> {
    Json(triage::analyze(&input.description, input.people_count.unwrap_or(1)))
}

async fn export_snapshot(State(state): State<store::AppState>) -> Json<model::Snapshot> {
    let g = state.inner.read().await;
    Json(model::Snapshot {
        version: 1,
        saved_at: chrono::Utc::now(),
        requests: g.requests.clone(),
        resources: g.resources.clone(),
    })
}

async fn seed_demo_requests(State(state): State<store::AppState>) -> Json<serde_json::Value> {
    use model::{CreateRequestInput, GeoPoint};
    let demos = vec![
        CreateRequestInput { name: "Asha & family".into(), contact: Some("555-201".into()), description: "Family of 6 trapped on rooftop, flood water rising, need rescue boat urgently".into(), people_count: Some(6), location: GeoPoint {lat:28.628, lon:77.218} },
        CreateRequestInput { name: "Ravi Kumar".into(), contact: Some("555-202".into()), description: "Elderly man with chest pain and trouble breathing, needs ambulance".into(), people_count: Some(1), location: GeoPoint {lat:28.615, lon:77.205} },
        CreateRequestInput { name: "Community kitchen".into(), contact: Some("555-203".into()), description: "50 people hungry, no food or clean water since yesterday".into(), people_count: Some(50), location: GeoPoint {lat:28.605, lon:77.225} },
        CreateRequestInput { name: "Mina Devi".into(), contact: Some("555-204".into()), description: "Pregnant woman needs transport to hospital for checkup, roads blocked".into(), people_count: Some(2), location: GeoPoint {lat:28.635, lon:77.195} },
        CreateRequestInput { name: "Shelter request".into(), contact: None, description: "House collapsed, family needs shelter and blankets for the night".into(), people_count: Some(4), location: GeoPoint {lat:28.598, lon:77.215} },
    ];
    let mut created = 0;
    for input in demos {
        let analysis = triage::analyze(&input.description, input.people_count.unwrap_or(1));
        let now = chrono::Utc::now();
        let req = HelpRequest {
            id: Uuid::new_v4(),
            name: input.name,
            contact: input.contact,
            description: input.description,
            location: input.location,
            people_count: input.people_count.unwrap_or(1),
            category: analysis.category,
            category_confidence: analysis.confidence,
            urgency: analysis.urgency,
            priority_score: analysis.priority_score,
            matched_resource_id: None,
            matched_resource_name: None,
            match_distance_km: None,
            match_reason: None,
            status: RequestStatus::Pending,
            created_at: now,
            updated_at: now,
        };
        state.add_request(req).await;
        created += 1;
    }
    Json(serde_json::json!({"seeded_requests": created}))
}
