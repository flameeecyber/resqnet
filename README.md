# ResQNet — Offline AI Crisis Triage & Resource Matching (Rust)

**ResQNet** is a single-binary, offline-first crisis response engine built in Rust. It helps communities and responders coordinate during disasters when internet connectivity is unreliable and coordination is chaotic.

It turns messy "help needed" reports into a **prioritized, explainable triage queue** and **automatically matches** them to the nearest available resources (medical, food, shelter, rescue, logistics).

> Built for the ML Empowerment Build Challenge — a practical, social-impact AI project that runs anywhere.

---

## The problem

During floods, earthquakes, fires, and other crises:
- requests for help arrive through fragmented channels (calls, texts, word-of-mouth)
- urgency is hard to judge quickly
- volunteers don't know who needs help most
- resources (ambulances, shelters, food) are mismatched to needs
- cloud services and APIs may be unavailable when they're needed most

The result: **delayed response and preventable harm**.

## The solution

ResQNet provides a local command center that:

1. **AI triage (explainable, offline):** analyzes free-text incident reports to classify the need (medical/food/shelter/rescue/logistics), detect urgency signals, and compute a priority score (0–100). Every decision includes the signals that triggered it.
2. **Smart geo-matching:** matches prioritized requests to the nearest suitable resource using Haversine distance + capacity + urgency scoring.
3. **Live operations dashboard:** a built-in web UI for submitting requests, viewing the ranked queue, and running matching with one click.
4. **Offline & portable:** a single Rust binary, no external APIs, no cloud dependencies. Runs on a laptop at a shelter, a community center, or a field station.

## Key features

- **Explainable AI triage engine** (rule-based NLP scoring, transparent signals)
  - category classification (medical/food/shelter/rescue/logistics)
  - urgency detection (critical/high/medium/low)
  - priority scoring that factors: signal confidence + urgency + people affected + category
- **Resource matching engine**
  - category-compatible matching
  - distance-aware (Haversine geo distance)
  - capacity-aware (decrements availability when matched)
  - priority-first greedy assignment
- **REST API** (Axum) for integration with SMS gateways, forms, or other tools
- **Built-in dashboard** (served by the same binary)
- **Demo data** seeded on startup for instant evaluation
- **Fast & safe**: Rust + Tokio async runtime

## Tech / Architecture

```
+---------------------+        +---------------------------+
|   Web Dashboard     | <----> |        Axum REST API      |
|  (static/index.html)|        |  /api/requests /resources |
+---------------------+        |  /api/match /api/stats    |
                               +-------------+-------------+
                                             |
                         +-------------------+-------------------+
                         |                                       |
               +---------v----------+                 +----------v---------+
               |   Triage Engine    |                 |   Matching Engine  |
               |  (triage.rs)       |                 |   (matcher.rs)     |
               |  - keyword signals |                 |  - haversine km    |
               |  - urgency rules   |                 |  - score & rank    |
               |  - priority score  |                 |  - capacity aware  |
               +--------------------+                 +--------------------+
                                             |
                                   +---------v----------+
                                   |   In-memory Store  |
                                   |  (RwLock, async)   |
                                   +--------------------+
```

## Run it

### Prerequisites
- Rust (stable) — https://rustup.rs

### Build & run
```bash
cargo run --release
# then open http://localhost:8080
```

Options:
```bash
cargo run --release -- --addr 0.0.0.0:8080
```

### Run tests
```bash
cargo test
```

## API (quick reference)

| Method | Endpoint | Description |
|---|---|---|
| GET | `/api/health` | health check |
| GET | `/api/stats` | dashboard stats |
| GET | `/api/requests` | list requests (priority-sorted) |
| POST | `/api/requests` | submit a help request (auto-triaged) |
| POST | `/api/requests/:id/resolve` | mark resolved |
| GET | `/api/resources` | list resources |
| POST | `/api/resources` | add a resource |
| POST | `/api/match` | run smart matching |
| POST | `/api/triage` | preview triage analysis for text |

### Example: submit a request
```bash
curl -X POST http://localhost:8080/api/requests \
  -H 'Content-Type: application/json' \
  -d '{
    "name": "Asha & family",
    "contact": "555-201",
    "description": "Family of 6 trapped on rooftop, flood water rising, need rescue boat urgently",
    "people_count": 6,
    "location": {"lat": 28.628, "lon": 77.218}
  }'
```

Example response (auto-triaged):
```json
{
  "category": "rescue",
  "category_confidence": 1.0,
  "urgency": "critical",
  "priority_score": 100.0,
  "status": "pending"
}
```

## Why this is meaningful

- **Social impact:** helps responders prioritize life-threatening needs first during disasters.
- **Accessible:** runs offline on modest hardware, no paid APIs, no accounts.
- **Transparent AI:** every triage decision shows its signals — critical for trust in high-stakes settings.
- **Extensible:** the API can plug into SMS/WhatsApp gateways, local mesh networks, or municipal systems.

## Future directions

- Pluggable ML model (ONNX) for multilingual classification, keeping the rule engine as fallback
- Persistent storage (SQLite) and sync/merge between field nodes
- SMS/WhatsApp intake via a gateway
- Map view with live pins and route suggestions
- Role-based access and audit log
- Multi-language support for global deployments

## License
MIT
