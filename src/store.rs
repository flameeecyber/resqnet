use crate::model::{CategoryCount, DashboardStats, HelpRequest, RequestStatus, Resource, Snapshot};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<RwLock<Inner>>,
    pub snapshot_path: Option<PathBuf>,
}

pub struct Inner {
    pub requests: Vec<HelpRequest>,
    pub resources: Vec<Resource>,
}

impl Default for Inner {
    fn default() -> Self {
        Self { requests: Vec::new(), resources: Vec::new() }
    }
}

impl AppState {
    pub fn new(snapshot_path: Option<PathBuf>) -> Self {
        Self {
            inner: Arc::new(RwLock::new(Inner::default())),
            snapshot_path,
        }
    }

    pub async fn add_request(&self, req: HelpRequest) -> HelpRequest {
        let mut g = self.inner.write().await;
        g.requests.push(req.clone());
        drop(g);
        self.persist().await;
        req
    }

    pub async fn list_requests(&self) -> Vec<HelpRequest> {
        let g = self.inner.read().await;
        let mut v = g.requests.clone();
        v.sort_by(|a, b| b.priority_score.partial_cmp(&a.priority_score).unwrap());
        v
    }

    pub async fn get_request(&self, id: Uuid) -> Option<HelpRequest> {
        let g = self.inner.read().await;
        g.requests.iter().find(|r| r.id == id).cloned()
    }

    pub async fn resolve_request(&self, id: Uuid) -> Option<HelpRequest> {
        let mut g = self.inner.write().await;
        let req = g.requests.iter_mut().find(|r| r.id == id)?;
        req.status = RequestStatus::Resolved;
        req.updated_at = chrono::Utc::now();
        let out = req.clone();
        drop(g);
        self.persist().await;
        Some(out)
    }

    pub async fn add_resource(&self, res: Resource) -> Resource {
        let mut g = self.inner.write().await;
        g.resources.push(res.clone());
        drop(g);
        self.persist().await;
        res
    }

    pub async fn list_resources(&self) -> Vec<Resource> {
        let g = self.inner.read().await;
        g.resources.clone()
    }

    pub async fn stats(&self) -> DashboardStats {
        let g = self.inner.read().await;
        let total_requests = g.requests.len();
        let pending = g.requests.iter().filter(|r| r.status == RequestStatus::Pending).count();
        let matched = g.requests.iter().filter(|r| r.status == RequestStatus::Matched).count();
        let resolved = g.requests.iter().filter(|r| r.status == RequestStatus::Resolved).count();
        let critical = g.requests.iter().filter(|r| matches!(r.urgency, crate::model::UrgencyLevel::Critical)).count();
        let high = g.requests.iter().filter(|r| matches!(r.urgency, crate::model::UrgencyLevel::High)).count();
        let total_resources = g.resources.len();
        let total_available_capacity = g.resources.iter().map(|r| r.available).sum();
        let people_pending = g.requests.iter().filter(|r| r.status != RequestStatus::Resolved).map(|r| r.people_count).sum();

        let mut map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for r in &g.requests {
            *map.entry(r.category.as_str().to_string()).or_insert(0) += 1;
        }
        let by_category = map
            .into_iter()
            .map(|(category, count)| CategoryCount { category, count })
            .collect();

        DashboardStats {
            total_requests,
            pending,
            matched,
            resolved,
            critical,
            high,
            total_resources,
            total_available_capacity,
            people_pending,
            by_category,
        }
    }

    /// Run matching on all pending requests. Mutates state in place.
    pub async fn run_matching(&self) -> Vec<crate::model::MatchResult> {
        let mut g = self.inner.write().await;
        let mut requests = std::mem::take(&mut g.requests);
        let mut resources = std::mem::take(&mut g.resources);
        let results = crate::matcher::match_all(&mut requests, &mut resources);
        g.requests = requests;
        g.resources = resources;
        drop(g);
        if !results.is_empty() {
            self.persist().await;
        }
        results
    }

    pub async fn seed_demo(&self) {
        use crate::model::{Category, GeoPoint, Resource};
        let demo_resources = vec![
            Resource { id: Uuid::new_v4(), name: "City General Hospital".into(), kind: Category::Medical, location: GeoPoint { lat: 28.6139, lon: 77.2090 }, capacity: 50, available: 20, contact: Some("+1-555-0101".into()), notes: Some("ER + trauma center".into()) },
            Resource { id: Uuid::new_v4(), name: "Red Cross Relief Unit".into(), kind: Category::Food, location: GeoPoint { lat: 28.6200, lon: 77.2100 }, capacity: 200, available: 120, contact: Some("+1-555-0102".into()), notes: Some("Meals & water kits".into()) },
            Resource { id: Uuid::new_v4(), name: "Community Shelter North".into(), kind: Category::Shelter, location: GeoPoint { lat: 28.6300, lon: 77.1900 }, capacity: 80, available: 35, contact: Some("+1-555-0103".into()), notes: Some("Beds, blankets, showers".into()) },
            Resource { id: Uuid::new_v4(), name: "Fire & Rescue Team Alpha".into(), kind: Category::Rescue, location: GeoPoint { lat: 28.6050, lon: 77.2150 }, capacity: 15, available: 10, contact: Some("+1-555-0104".into()), notes: Some("Boat + rope rescue".into()) },
            Resource { id: Uuid::new_v4(), name: "Volunteer Logistics Hub".into(), kind: Category::Logistics, location: GeoPoint { lat: 28.6180, lon: 77.2300 }, capacity: 40, available: 25, contact: Some("+1-555-0105".into()), notes: Some("Vehicles & supplies".into()) },
            Resource { id: Uuid::new_v4(), name: "Mobile Medical Van".into(), kind: Category::Medical, location: GeoPoint { lat: 28.6400, lon: 77.2000 }, capacity: 15, available: 15, contact: Some("+1-555-0106".into()), notes: Some("On-site first aid".into()) },
        ];
        let mut g = self.inner.write().await;
        if g.resources.is_empty() && g.requests.is_empty() {
            g.resources.extend(demo_resources);
        }
    }

    pub async fn load_snapshot(&self) -> std::io::Result<bool> {
        let Some(path) = &self.snapshot_path else { return Ok(false); };
        if !path.exists() { return Ok(false); }
        let data = tokio::fs::read(path).await?;
        let snap: Snapshot = serde_json::from_slice(&data).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut g = self.inner.write().await;
        g.requests = snap.requests;
        g.resources = snap.resources;
        Ok(true)
    }

    pub async fn persist(&self) {
        let Some(path) = &self.snapshot_path else { return; };
        let g = self.inner.read().await;
        let snap = Snapshot {
            version: 1,
            saved_at: chrono::Utc::now(),
            requests: g.requests.clone(),
            resources: g.resources.clone(),
        };
        if let Some(parent) = path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        if let Ok(data) = serde_json::to_vec_pretty(&snap) {
            let _ = tokio::fs::write(path, data).await;
        }
    }
}
