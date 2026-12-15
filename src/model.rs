use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Medical,
    Food,
    Shelter,
    Rescue,
    Logistics,
    Other,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Medical => "medical",
            Category::Food => "food",
            Category::Shelter => "shelter",
            Category::Rescue => "rescue",
            Category::Logistics => "logistics",
            Category::Other => "other",
        }
    }
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrgencyLevel {
    Critical,
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelpRequest {
    pub id: Uuid,
    pub name: String,
    pub contact: Option<String>,
    pub description: String,
    pub location: GeoPoint,
    pub people_count: u32,
    pub category: Category,
    pub category_confidence: f64,
    pub urgency: UrgencyLevel,
    pub priority_score: f64,
    pub matched_resource_id: Option<Uuid>,
    pub matched_resource_name: Option<String>,
    pub match_distance_km: Option<f64>,
    pub match_reason: Option<String>,
    pub status: RequestStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    Pending,
    Matched,
    Resolved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resource {
    pub id: Uuid,
    pub name: String,
    pub kind: Category,
    pub location: GeoPoint,
    pub capacity: u32,
    pub available: u32,
    pub contact: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRequestInput {
    pub name: String,
    pub contact: Option<String>,
    pub description: String,
    pub location: GeoPoint,
    pub people_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateResourceInput {
    pub name: String,
    pub kind: Category,
    pub location: GeoPoint,
    pub capacity: u32,
    pub available: Option<u32>,
    pub contact: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResult {
    pub request_id: Uuid,
    pub resource_id: Uuid,
    pub resource_name: String,
    pub distance_km: f64,
    pub score: f64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriageAnalysis {
    pub category: Category,
    pub confidence: f64,
    pub urgency: UrgencyLevel,
    pub priority_score: f64,
    pub recommended_action: String,
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_requests: usize,
    pub pending: usize,
    pub matched: usize,
    pub resolved: usize,
    pub critical: usize,
    pub high: usize,
    pub total_resources: usize,
    pub total_available_capacity: u32,
    pub people_pending: u32,
    pub by_category: Vec<CategoryCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryCount {
    pub category: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub saved_at: DateTime<Utc>,
    pub requests: Vec<HelpRequest>,
    pub resources: Vec<Resource>,
}
