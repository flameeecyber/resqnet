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
    /// Seed demo resources on startup
    #[arg(long, default_value_t = true)]
    seed: bool,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "resqnet=info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let args = Args::parse();
    let state = store::AppState::new();
    if args.seed {
        state.seed_demo().await;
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
        status: RequestStatus::Pending,
        created_at: chrono::Utc::now(),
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
