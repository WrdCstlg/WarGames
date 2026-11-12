# Project Polemos -- Baseline Architecture & Platform Boundary

## 1. Executive Summary
Project Polemos is a multi-scale deterministic wargaming simulation, analysis, and C4ISR visualization platform scaling from meter-level tactical firefights to multi-theater strategic wars across Native Desktop (Tauri v2) and Web (WASM / Cloud) runtimes.

## 2. Four-Ring Inward Dependency Architecture

| Ring | Crates / Packages | Responsibility & Constraints |
| :--- | :--- | :--- |
| **Ring 0** | `packages/schemas` (`polemos-schemas`, `@polemos/schemas`), `crates/sim-geodesy` | FlatBuffers (`.fbs`) wire schemas, C-BML & SISO MSDL Draft 2020-12 JSON schemas, and pure Rust WGS-84/ECEF ellipsoid geodesy (`Wgs84GeodesicSolver` Vincenty direct/inverse + 5-step Newton-Bowring `Wgs84Coord::from_ecef`). Zero I/O, zero async runtime dependencies, full `wasm32-unknown-unknown` portability. |
| **Ring 1** | `crates/sim-invariants` (Ring 1A), `crates/sim-core` (Ring 1B) | Sealed `ValidatedOrder`, `ValidatedDisaggregation`, and `ValidatedReaggregation` capability tokens, deterministic largest-remainder MORS hull/fuel/munition conservation gate, `IndexMap` ECS state, WGS-84 ellipsoid waypoint kinematics (`kinematics.rs`), `ChaCha8Rng` Hughes salvo + RK4 Lanchester Square/Linear differential combat solvers (`combat.rs`), spatial dispersion & hull-weighted centroid re-aggregation (`scale.rs`), and `(master_seed, tick_index, subsystem_tag, entity_id)` `ChaCha8Rng` stream derivation. Imports Ring 0 only. |
| **Ring 2** | `crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics` | Operational and analytical persistence adapters (PostgreSQL/PostGIS/TimescaleDB, SQLite WAL + R-Tree, DuckDB OLAP), wgpu viewshed compute pipeline interfaces, and grammar-constrained C-BML AI adapters. `duckdb` is strictly confined to `sim-analytics` and `data-ingest`. |
| **Ring 3** | `apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client` | Native Tauri v2 desktop shell (`polemos-asset://` HTTP 206 byte-range handler + async Tokio IPC), non-root containerized Axum multiplayer gateway with RBAC Perceptual Fog-of-War filtering, MIL-STD-2525E symbology, and React 19 UI shell. |

## 3. Domain, Store & Adapter Structural Model (`SE-3`)

Every class box below maps 1:1 to a `Test-Path`-verified workspace path:
- `PolemosSchemas`: `packages/schemas/src/lib.rs`
- `Wgs84GeodesicSolver`: `crates/sim-geodesy/src/lib.rs`
- `OrderAndConservationValidators`: `crates/sim-invariants/src/lib.rs`
- `DeterministicWorldEcs`: `crates/sim-core/src/lib.rs`
- `WaypointKinematics`: `crates/sim-core/src/kinematics.rs`
- `CombatSolvers`: `crates/sim-core/src/combat.rs`
- `ScaleTransitionEngine`: `crates/sim-core/src/scale.rs`
- `OperationalAndTelemetryStores`: `crates/data-ingest/src/lib.rs`
- `AfterActionAnalyticsEngine`: `crates/sim-analytics/src/lib.rs`
- `CloudGatewayService`: `services/cloud-gateway/src/lib.rs`
- `DesktopTauriShell`: `apps/desktop-tauri/src/lib.rs`
- `UiClientShell`: `packages/ui-client/src/App.tsx`

```mermaid
classDiagram
    class PolemosSchemas {
        <<Ring 0: packages/schemas/src/lib.rs>>
        +validate_cbml_order_json()
        +validate_msdl_scenario_json()
        +wire::WorldStateFrame
    }
    class Wgs84GeodesicSolver {
        <<Ring 0: crates/sim-geodesy/src/lib.rs>>
        +solve_inverse(a, b) GeodesicInverseResult
        +solve_direct(origin, az_deg, dist_m) Wgs84Coord
        +from_ecef(ecef) Wgs84Coord
    }
    class OrderAndConservationValidators {
        <<Ring 1A: crates/sim-invariants/src/lib.rs>>
        +validate(order) ValidatedOrder
        +plan_equal_disaggregation() ValidatedDisaggregation
        +verify_reaggregation() ValidatedReaggregation
    }
    class DeterministicWorldEcs {
        <<Ring 1B: crates/sim-core/src/lib.rs>>
        -units IndexMap~u64, UnitEcsComponent~
        +apply_validated_order(ValidatedOrder)
        +disaggregate_formation(ValidatedDisaggregation)
        +reaggregate_formation(ValidatedReaggregation)
        +step_tick(dt_s) Vec~EngagementTelemetryRecord~
        +compute_state_sha256() [u8; 32]
    }
    class WaypointKinematics {
        <<Ring 1B: crates/sim-core/src/kinematics.rs>>
        +advance_geodesic_waypoints()
    }
    class CombatSolvers {
        <<Ring 1B: crates/sim-core/src/combat.rs>>
        +resolve_tactical_salvo()
        +solve_lanchester_rk4()
    }
    class ScaleTransitionEngine {
        <<Ring 1B: crates/sim-core/src/scale.rs>>
        +disaggregate_positions_around_centroid()
        +hull_weighted_wgs84_centroid()
    }
    class OperationalAndTelemetryStores {
        <<Ring 2: crates/data-ingest/src/lib.rs>>
        +SqliteOperationalStore
        +DuckDbTelemetryStore
        +insert_engagement(EngagementTelemetryRecord)
    }
    class AfterActionAnalyticsEngine {
        <<Ring 2: crates/sim-analytics/src/lib.rs>>
        +summarize_run_lethality()
    }
    class CloudGatewayService {
        <<Ring 3: services/cloud-gateway/src/lib.rs>>
        +resolve_gateway_bind_addr()
        +serialize_world_state_frame_for_role()
        +build_gateway_router()
    }
    class DesktopTauriShell {
        <<Ring 3: apps/desktop-tauri/src/lib.rs>>
        +polemos_asset_protocol_206()
        +step_simulation_async()
    }
    class UiClientShell {
        <<Ring 3: packages/ui-client/src/App.tsx>>
        +C4ISR Viewport & Telemetry HUD
    }

    OrderAndConservationValidators "1" --> "1" PolemosSchemas : validates against
    DeterministicWorldEcs "1" *-- "1" WaypointKinematics : delegates maneuver
    DeterministicWorldEcs "1" *-- "1" CombatSolvers : delegates attrition
    DeterministicWorldEcs "1" *-- "1" ScaleTransitionEngine : delegates scale shift
    DeterministicWorldEcs "1" --> "1..*" OrderAndConservationValidators : requires sealed tokens
    WaypointKinematics "1" --> "1" Wgs84GeodesicSolver : Vincenty step
    CombatSolvers "1" --> "1" Wgs84GeodesicSolver : ellipsoid range
    ScaleTransitionEngine "1" --> "1" Wgs84GeodesicSolver : chord-sag-free centroid
    OperationalAndTelemetryStores "1" --> "1" DeterministicWorldEcs : persists telemetry
    AfterActionAnalyticsEngine "1" --> "1" OperationalAndTelemetryStores : OLAP queries
    CloudGatewayService "1" --> "1" DeterministicWorldEcs : reads state under RwLock
    CloudGatewayService "1" --> "1" PolemosSchemas : emits PLWS FlatBuffers
    DesktopTauriShell "1" --> "1" DeterministicWorldEcs : async IPC orchestration
    UiClientShell "1..*" --> "1" CloudGatewayService : WebSocket /ws/sim/:run_id
```

## 4. Multi-Actor Order Adjudication & RBAC Fog-of-War Sequence (`SE-3`)

```mermaid
sequenceDiagram
    participant Client as UiClientShell (packages/ui-client/src/App.tsx)
    participant Gateway as CloudGatewayService (services/cloud-gateway/src/lib.rs)
    participant Validator as OrderValidator (crates/sim-invariants/src/lib.rs)
    participant WorldEcs as DeterministicWorldEcs (crates/sim-core/src/lib.rs)
    participant DuckDb as DuckDbTelemetryStore (crates/data-ingest/src/lib.rs)

    Client->>+Gateway: GET /ws/sim/:run_id?role=...
    alt Missing or Unrecognized RBAC Role (Fail-Closed SE-4)
        Gateway-->>Client: HTTP 400 Bad Request (Upgrade Rejected)
    else Valid SessionRole (BlueCommand | WhiteCellAdjudicator)
        Gateway-->>Client: HTTP 101 Switching Protocols
    end
    deactivate Gateway

    Client->>+Validator: Submit C-BML Order JSON
    alt Schema / Kinematic / MORS Invariant Violation
        Validator-->>Client: Err(OrderValidationError) -- ECS State Unchanged
    else Valid C-BML Order
        Validator->>+WorldEcs: apply_validated_order(ValidatedOrder)
        WorldEcs->>WorldEcs: step_tick(dt_s) [Vincenty + ChaCha8Rng Salvo / RK4 Lanchester]
        WorldEcs-->>-DuckDb: insert_engagement(geodesic_range_m)
        DuckDb-->>WorldEcs: Ok(())
    end
    deactivate Validator

    Gateway->>+WorldEcs: RwLock::read() snapshot
    WorldEcs-->>-Gateway: Active Units & SHA-256 Digest
    alt role == WhiteCellAdjudicator
        Gateway-->>Client: Binary PLWS WorldStateFrame (WhiteCellGroundTruth + truth_entities)
    else role != WhiteCellAdjudicator
        Gateway-->>Client: Binary PLWS WorldStateFrame (FactionSensorFiltered, truth_entities omitted)
    end
```

## 5. Five-Persona Structural Safeguards

1. **MORS Operations Research Analyst:** Enforces positive platform mass, `[0.0, 1.0]` probability and readiness bounds, non-negative magazines, and strict hull/fuel/munition conservation across scale transitions.
2. **Deterministic Systems Architect:** Enforces `clippy::disallowed_types` banning `std::collections::HashMap` and `std::collections::HashSet`, `clippy::float_cmp`, seeded `ChaCha8Rng` key derivation, and async-only Tokio Tauri IPC commands.
3. **Geospatial & GIS Lead:** Enforces `GEOGRAPHY(PointZ, 4326)` and `GEOGRAPHY(LineStringZ, 4326)` in PostgreSQL/PostGIS, synchronized R-Tree spatial virtual tables in SQLite, and precomputed WGS-84 ellipsoid `geodesic_range_m` in DuckDB OLAP telemetry.
4. **Adversarial AI & Verification Lead:** Isolates all AI command agents behind `cbml_order.schema.json` and `sim_invariants::OrderValidator`, requiring a sealed `ValidatedOrder` capability token before `sim-core` mutates state.
5. **Multiplayer Netcode & Security Lead:** Enforces server-side RBAC Perceptual Fog-of-War in `services/cloud-gateway` (omitting `truth_entities` at the FlatBuffers byte level for non-White-Cell sessions), path-traversal sandboxing in `polemos-asset://`, and `chk_license_commercial_gate` on `dataset_provenance`.
