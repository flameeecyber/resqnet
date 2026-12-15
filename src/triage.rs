use crate::model::{Category, TriageAnalysis, UrgencyLevel};

/// A keyword rule: (keyword, category, weight)
struct Rule {
    keyword: &'static str,
    category: Category,
    weight: f64,
}

/// Rule-based "AI" triage engine.
/// Uses a transparent, auditable scoring model (explainable AI) that works fully offline.
/// It classifies the request into a category, estimates urgency, and computes a priority score.
/// The score blends: category confidence + urgency signals + people affected + vulnerability keywords.
pub fn analyze(description: &str, people_count: u32) -> TriageAnalysis {
    let text = description.to_lowercase();
    let rules: Vec<Rule> = build_rules();

    let mut scores: std::collections::HashMap<Category, f64> = std::collections::HashMap::new();
    let mut signals: Vec<String> = Vec::new();

    for rule in &rules {
        if text.contains(rule.keyword) {
            *scores.entry(rule.category.clone()).or_insert(0.0) += rule.weight;
            signals.push(format!("keyword:'{}' -> {}", rule.keyword, rule.category.as_str()));
        }
    }

    // Default to Other if nothing matched
    let (category, raw_score) = scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(c, s)| (c.clone(), *s))
        .unwrap_or((Category::Other, 0.5));

    // Normalize confidence (cap at 1.0)
    let confidence = (raw_score / 5.0).min(1.0).max(0.35);

    // Urgency detection
    let (urgency, urgency_boost, urgency_signals) = detect_urgency(&text);
    signals.extend(urgency_signals);

    // People factor: more people => higher priority (log-like scaling)
    let people_factor = ((people_count.max(1) as f64).ln_1p() / 5.0).min(1.0);
    if people_count > 1 {
        signals.push(format!("people_affected:{}", people_count));
    }

    // Priority score: 0-100
    let mut priority = 30.0; // base
    priority += confidence * 25.0;
    priority += urgency_boost;
    priority += people_factor * 20.0;

    // Critical category bump for medical/rescue
    if matches!(category, Category::Medical | Category::Rescue) {
        priority += 5.0;
    }

    let priority_score = priority.min(100.0);
    let recommended_action = recommend(&category, &urgency).to_string();

    TriageAnalysis {
        category,
        confidence: (confidence * 100.0).round() / 100.0,
        urgency,
        priority_score: (priority_score * 10.0).round() / 10.0,
        recommended_action,
        signals,
    }
}

fn recommend(category: &Category, urgency: &UrgencyLevel) -> &'static str {
    match (category, urgency) {
        (Category::Medical, UrgencyLevel::Critical) => "Dispatch nearest medical team/ambulance immediately. Prepare for life-threatening condition.",
        (Category::Medical, _) => "Assign nearest medical resource and confirm transport/medication availability.",
        (Category::Rescue, UrgencyLevel::Critical) => "Dispatch rescue team immediately. Prioritize life-safety extraction.",
        (Category::Rescue, _) => "Assign rescue team and confirm access route/equipment.",
        (Category::Food, UrgencyLevel::High) | (Category::Food, UrgencyLevel::Critical) => "Prioritize water/food delivery; include infant/medical dietary needs if reported.",
        (Category::Food, _) => "Schedule food/water supply delivery to the reported location.",
        (Category::Shelter, UrgencyLevel::High) | (Category::Shelter, UrgencyLevel::Critical) => "Allocate emergency shelter/bedding now; prioritize vulnerable people.",
        (Category::Shelter, _) => "Assign shelter capacity and share check-in instructions.",
        (Category::Logistics, _) => "Assign transport/logistics support and confirm pickup window.",
        (Category::Other, UrgencyLevel::Critical) | (Category::Other, UrgencyLevel::High) => "Escalate to coordinator for rapid manual triage and dispatch.",
        (Category::Other, _) => "Queue for coordinator review and gather more details.",
    }
}

fn detect_urgency(text: &str) -> (UrgencyLevel, f64, Vec<String>) {
    let critical = [
        "unconscious", "not breathing", "bleeding heavily", "heart attack",
        "stroke", "trapped", "drowning", "fire", "gunshot", "collapsed",
        "severe burn", "chest pain", "anaphylaxis", "suicide", "overdose",
        "earthquake collapse", "buried", "life threatening", "critical",
    ];
    let high = [
        "broken bone", "fracture", "fever", "pregnant", "infant", "baby",
        "elderly", "disabled", "diabetic", "asthma", "no water", "dehydrated",
        "stranded", "flooded", "injured", "injury", "urgent", "asap",
        "emergency", "lost", "missing child",
    ];
    let medium = [
        "need medicine", "medication", "sick", "hungry", "no food",
        "need shelter", "cold", "homeless", "evacuate", "evacuation",
        "supplies", "transport", "stuck",
    ];

    let mut signals = Vec::new();
    for k in critical.iter() {
        if text.contains(k) {
            signals.push(format!("urgency_signal:'{}'", k));
            return (UrgencyLevel::Critical, 35.0, signals);
        }
    }
    for k in high.iter() {
        if text.contains(k) {
            signals.push(format!("urgency_signal:'{}'", k));
            return (UrgencyLevel::High, 22.0, signals);
        }
    }
    for k in medium.iter() {
        if text.contains(k) {
            signals.push(format!("urgency_signal:'{}'", k));
            return (UrgencyLevel::Medium, 10.0, signals);
        }
    }
    (UrgencyLevel::Low, 0.0, signals)
}

fn build_rules() -> Vec<Rule> {
    vec![
        // Medical
        Rule { keyword: "injured", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "injury", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "bleeding", category: Category::Medical, weight: 2.5 },
        Rule { keyword: "unconscious", category: Category::Medical, weight: 3.0 },
        Rule { keyword: "breathing", category: Category::Medical, weight: 2.5 },
        Rule { keyword: "medicine", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "medication", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "doctor", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "hospital", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "ambulance", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "sick", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "fever", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "pain", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "broken", category: Category::Medical, weight: 1.8 },
        Rule { keyword: "fracture", category: Category::Medical, weight: 1.8 },
        Rule { keyword: "burn", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "pregnant", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "diabetic", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "insulin", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "asthma", category: Category::Medical, weight: 1.5 },
        Rule { keyword: "heart", category: Category::Medical, weight: 2.0 },
        Rule { keyword: "stroke", category: Category::Medical, weight: 2.5 },
        Rule { keyword: "overdose", category: Category::Medical, weight: 2.5 },
        // Food
        Rule { keyword: "food", category: Category::Food, weight: 2.0 },
        Rule { keyword: "hungry", category: Category::Food, weight: 2.0 },
        Rule { keyword: "starving", category: Category::Food, weight: 2.5 },
        Rule { keyword: "water", category: Category::Food, weight: 1.8 },
        Rule { keyword: "dehydrated", category: Category::Food, weight: 2.2 },
        Rule { keyword: "thirsty", category: Category::Food, weight: 1.8 },
        Rule { keyword: "groceries", category: Category::Food, weight: 1.5 },
        Rule { keyword: "meal", category: Category::Food, weight: 1.5 },
        Rule { keyword: "baby formula", category: Category::Food, weight: 2.5 },
        // Shelter
        Rule { keyword: "shelter", category: Category::Shelter, weight: 2.0 },
        Rule { keyword: "homeless", category: Category::Shelter, weight: 2.0 },
        Rule { keyword: "house", category: Category::Shelter, weight: 1.0 },
        Rule { keyword: "roof", category: Category::Shelter, weight: 1.2 },
        Rule { keyword: "cold", category: Category::Shelter, weight: 1.5 },
        Rule { keyword: "blanket", category: Category::Shelter, weight: 1.5 },
        Rule { keyword: "tent", category: Category::Shelter, weight: 1.5 },
        Rule { keyword: "evacuate", category: Category::Shelter, weight: 1.5 },
        Rule { keyword: "evacuation", category: Category::Shelter, weight: 1.5 },
        Rule { keyword: "flooded", category: Category::Shelter, weight: 1.8 },
        // Rescue
        Rule { keyword: "trapped", category: Category::Rescue, weight: 3.0 },
        Rule { keyword: "stuck", category: Category::Rescue, weight: 1.8 },
        Rule { keyword: "rescue", category: Category::Rescue, weight: 2.5 },
        Rule { keyword: "drowning", category: Category::Rescue, weight: 3.0 },
        Rule { keyword: "fire", category: Category::Rescue, weight: 2.5 },
        Rule { keyword: "collapsed", category: Category::Rescue, weight: 2.5 },
        Rule { keyword: "buried", category: Category::Rescue, weight: 2.5 },
        Rule { keyword: "missing", category: Category::Rescue, weight: 2.0 },
        Rule { keyword: "lost", category: Category::Rescue, weight: 1.5 },
        Rule { keyword: "stranded", category: Category::Rescue, weight: 2.0 },
        // Logistics
        Rule { keyword: "transport", category: Category::Logistics, weight: 2.0 },
        Rule { keyword: "ride", category: Category::Logistics, weight: 1.2 },
        Rule { keyword: "vehicle", category: Category::Logistics, weight: 1.5 },
        Rule { keyword: "fuel", category: Category::Logistics, weight: 1.5 },
        Rule { keyword: "supplies", category: Category::Logistics, weight: 1.8 },
        Rule { keyword: "delivery", category: Category::Logistics, weight: 1.5 },
        Rule { keyword: "wheelchair", category: Category::Logistics, weight: 1.8 },
        Rule { keyword: "generator", category: Category::Logistics, weight: 1.5 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_medical() {
        let a = analyze("person bleeding heavily and unconscious", 1);
        assert_eq!(a.category, Category::Medical);
        assert!(matches!(a.urgency, UrgencyLevel::Critical));
        assert!(a.priority_score > 70.0);
        assert!(!a.recommended_action.is_empty());
    }

    #[test]
    fn classifies_food() {
        let a = analyze("we are hungry and need food and water for family", 5);
        assert_eq!(a.category, Category::Food);
    }

    #[test]
    fn classifies_rescue() {
        let a = analyze("trapped under collapsed building", 2);
        assert_eq!(a.category, Category::Rescue);
        assert!(matches!(a.urgency, UrgencyLevel::Critical));
    }

    #[test]
    fn more_people_raise_priority() {
        let a1 = analyze("need medicine", 1);
        let a2 = analyze("need medicine", 20);
        assert!(a2.priority_score > a1.priority_score);
    }
}
