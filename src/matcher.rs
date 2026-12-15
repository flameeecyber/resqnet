use crate::model::{HelpRequest, MatchResult, RequestStatus, Resource};

/// Haversine distance in kilometers between two lat/lon points.
pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    r * c
}

/// Score a candidate resource for a request.
/// Higher is better. Factors:
/// - category match (must match)
/// - distance (closer is better)
/// - available capacity relative to people_count
/// - request priority
pub fn score_match(req: &HelpRequest, res: &Resource) -> Option<MatchResult> {
    if res.kind != req.category {
        return None;
    }
    if res.available == 0 {
        return None;
    }

    let distance_km = haversine_km(req.location.lat, req.location.lon, res.location.lat, res.location.lon);

    // Distance score: 0-50 (closer = higher). 0km => 50, 50km+ => ~0
    let distance_score = (50.0 - distance_km).max(0.0);

    // Capacity score: 0-30
    let needed = req.people_count.max(1);
    let capacity_ratio = (res.available as f64 / needed as f64).min(2.0) / 2.0;
    let capacity_score = capacity_ratio * 30.0;

    // Priority contribution: 0-20
    let priority_score = (req.priority_score / 100.0) * 20.0;

    let total = distance_score + capacity_score + priority_score;

    let reason = format!(
        "category match ({}), distance {:.2}km, resource available {}/{}, request priority {:.1}",
        res.kind, distance_km, res.available, res.capacity, req.priority_score
    );

    Some(MatchResult {
        request_id: req.id,
        resource_id: res.id,
        resource_name: res.name.clone(),
        distance_km: (distance_km * 100.0).round() / 100.0,
        score: (total * 10.0).round() / 10.0,
        reason,
    })
}

/// Find the best resource for a request.
pub fn best_match(req: &HelpRequest, resources: &[Resource]) -> Option<MatchResult> {
    resources
        .iter()
        .filter_map(|r| score_match(req, r))
        .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap())
}

/// Match as many pending requests as possible to resources.
/// Greedy strategy: process highest-priority requests first, pick best resource, decrement availability.
/// Returns list of match results applied.
pub fn match_all(requests: &mut [HelpRequest], resources: &mut [Resource]) -> Vec<MatchResult> {
    // Sort request indices by priority desc
    let mut indices: Vec<usize> = (0..requests.len()).collect();
    indices.sort_by(|&a, &b| {
        requests[b]
            .priority_score
            .partial_cmp(&requests[a].priority_score)
            .unwrap()
    });

    let mut results = Vec::new();

    for idx in indices {
        let req = &requests[idx];
        if req.status != RequestStatus::Pending {
            continue;
        }
        // Find best match among resources with availability
        let best = {
            let req_clone = req.clone();
            best_match(&req_clone, resources)
        };

        if let Some(m) = best {
            // Apply match
            if let Some(res) = resources.iter_mut().find(|r| r.id == m.resource_id) {
                let needed = requests[idx].people_count.max(1);
                res.available = res.available.saturating_sub(needed.min(res.available));
            }
            let now = chrono::Utc::now();
            requests[idx].status = RequestStatus::Matched;
            requests[idx].matched_resource_id = Some(m.resource_id);
            requests[idx].matched_resource_name = Some(m.resource_name.clone());
            requests[idx].match_distance_km = Some(m.distance_km);
            requests[idx].match_reason = Some(m.reason.clone());
            requests[idx].updated_at = now;
            results.push(m);
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, GeoPoint, RequestStatus, UrgencyLevel};
    use chrono::Utc;
    use uuid::Uuid;

    fn sample_req(cat: Category, lat: f64, lon: f64, priority: f64) -> HelpRequest {
        HelpRequest {
            id: Uuid::new_v4(),
            name: "Test".into(),
            contact: None,
            description: "test".into(),
            location: GeoPoint { lat, lon },
            people_count: 2,
            category: cat,
            category_confidence: 0.9,
            urgency: UrgencyLevel::High,
            priority_score: priority,
            matched_resource_id: None,
            matched_resource_name: None,
            match_distance_km: None,
            match_reason: None,
            status: RequestStatus::Pending,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn sample_res(kind: Category, lat: f64, lon: f64, available: u32) -> Resource {
        Resource {
            id: Uuid::new_v4(),
            name: "Res".into(),
            kind,
            location: GeoPoint { lat, lon },
            capacity: 10,
            available,
            contact: None,
            notes: None,
        }
    }

    #[test]
    fn haversine_zero() {
        let d = haversine_km(10.0, 10.0, 10.0, 10.0);
        assert!(d.abs() < 0.001);
    }

    #[test]
    fn matches_same_category_closer() {
        let req = sample_req(Category::Medical, 28.61, 77.20, 80.0);
        let near = sample_res(Category::Medical, 28.62, 77.21, 5);
        let far = sample_res(Category::Medical, 29.50, 78.50, 5);
        let m_near = score_match(&req, &near).unwrap();
        let m_far = score_match(&req, &far).unwrap();
        assert!(m_near.score > m_far.score);
    }

    #[test]
    fn no_match_wrong_category() {
        let req = sample_req(Category::Medical, 0.0, 0.0, 50.0);
        let res = sample_res(Category::Food, 0.0, 0.0, 5);
        assert!(score_match(&req, &res).is_none());
    }

    #[test]
    fn match_all_assigns() {
        let mut reqs = vec![sample_req(Category::Food, 1.0, 1.0, 90.0)];
        let mut ress = vec![sample_res(Category::Food, 1.0, 1.0, 5)];
        let results = match_all(&mut reqs, &mut ress);
        assert_eq!(results.len(), 1);
        assert_eq!(reqs[0].status, RequestStatus::Matched);
        assert!(ress[0].available < 5);
        assert!(reqs[0].matched_resource_name.is_some());
    }
}
