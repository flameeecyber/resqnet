# Devpost Submission Draft — ResQNet

## Project Title
ResQNet — Offline AI Crisis Triage & Resource Matching Engine (Rust)

## Tagline
When disasters strike and the internet doesn't, ResQNet turns chaos into a prioritized action plan.

## Project Description

### Problem Statement
During natural disasters and community emergencies (floods, earthquakes, fires, heatwaves), response fails at the coordination layer:
- Help requests arrive as unstructured messages from many channels.
- Critical cases (trapped, bleeding, not breathing) get buried among lower-urgency requests.
- Volunteers and coordinators don't know which resource (ambulance, shelter, food, rescue team) is closest and available.
- Cloud-based tools and external APIs often fail exactly when infrastructure is damaged.

This leads to delayed response and preventable harm — especially in under-resourced communities.

### Solution Overview
ResQNet is an offline-first, single-binary crisis response engine built in Rust. It acts as a local command center that:

1. **Ingests help requests** as free-text reports (from a web dashboard or REST API).
2. **Runs explainable AI triage** locally to classify each request (medical/food/shelter/rescue/logistics), detect urgency (critical/high/medium/low), compute a priority score (0–100), and generate a recommended action. Every decision includes the human-readable signals that produced it.
3. **Matches requests to resources** using a geo-aware scoring engine (Haversine distance + capacity + priority) so the most urgent cases get the nearest suitable help first.
4. **Shows a live operations dashboard** for coordinators to track pending/matched/resolved cases in real time, with JSON snapshot export for field reporting.

Because it is a single Rust binary with no cloud APIs and no external model dependencies, it can run on a laptop in a shelter, a community center, or a field response vehicle. State is persisted locally to a JSON snapshot so operations survive restarts.

### Key Features
- **Explainable AI triage (offline):** transparent rule-based NLP scoring that outputs category, urgency, priority score, recommended action, and the exact signals detected (e.g., `keyword:'trapped' -> rescue`, `urgency_signal:'trouble breathing'`). This makes decisions auditable in high-stakes situations.
- **Smart resource matching:** category-compatible matching ranked by distance (Haversine km), available capacity, and request priority; automatically decrements resource availability when matches are made; records match reason on the request.
- **Priority queue dashboard:** requests are ranked by AI priority score so responders see the most critical cases first, including people-affected counts and live stats.
- **Built-in REST API:** endpoints for requests, resources, triage preview, matching, stats, export, and demo seeding — ready to integrate with SMS gateways or local data collection tools.
- **Offline / zero-dependency deploy:** no API keys, no internet required, no paid services. Runs as one binary; Dockerfile included.
- **Safe & fast:** built with Rust + Axum + Tokio for reliability and performance; includes automated tests and CI workflow.

### How it works (AI/ML component)
ResQNet uses an explainable AI triage engine:
- **Text signal extraction:** scans incident descriptions for domain keywords and vulnerability/urgency indicators.
- **Category scoring:** weighted keyword scoring across 5 emergency categories.
- **Urgency inference:** critical/high/medium/low detection from life-threatening signals (e.g., "not breathing", "trapped", "chest pain").
- **Priority model:** combines confidence, urgency boost, people-affected factor (log-scaled), and category criticality into a 0–100 score.
- **Transparent output:** returns the signals behind each decision and a recommended action, so humans can verify and override.

This design was chosen deliberately for crisis contexts: it is deterministic, auditable, fast, and works without internet or GPUs. The architecture is pluggable so an ONNX multilingual classifier can be added later while keeping the rule engine as a safe fallback.

### Social Impact
- Helps communities respond faster during disasters by prioritizing life-threatening needs.
- Designed for low-connectivity, low-resource environments.
- Free, open, and portable — no vendor lock-in or API costs.
- Useful for NGOs, community responders, campus emergency teams, and local governments.

### Built With
- Rust
- Axum (web framework)
- Tokio (async runtime)
- Serde (serialization)
- HTML/CSS/JavaScript (dashboard)
- Explainable rule-based AI / NLP keyword scoring
- Haversine geo-distance matching

### What's next
- ONNX multilingual ML model for local-language triage (with rule fallback)
- SQLite persistence and sync/merge between field nodes
- SMS/WhatsApp intake gateway
- Map view with live pins and route suggestions
- Role-based access and audit logs

## Demo / How to run
```bash
cargo run --release
# open http://localhost:8080
```

## Try the API
```bash
curl -X POST http://localhost:8080/api/requests \
  -H 'Content-Type: application/json' \
  -d '{"name":"Asha","description":"Family trapped on rooftop, flood rising, need rescue boat urgently","people_count":6,"location":{"lat":28.628,"lon":77.218}}'
```

Returns AI triage: `category=rescue, urgency=critical, priority_score=100.0` with detected signals and a recommended action.
