# Project Polemos -- Baseline Architecture & Platform Boundary

## 1. Executive Summary
Project Polemos is a multi-scale deterministic wargaming simulation, analysis, and C4ISR visualization platform scaling from meter-level tactical firefights to multi-theater strategic wars across Native Desktop (Tauri v2) and Web (WASM / Cloud) runtimes.

## 2. Four-Ring Inward Dependency Architecture

| Ring | Crates / Packages | Responsibility & Constraints |
| :--- | :--- | :--- |
| **Ring 0** | `packages/schemas` (`polemos-schemas`, `@polemos/schemas`), `crates/sim-geodesy` | FlatBuffers (`.fbs`) wire schemas, C-BML & SISO MSDL Draft 2020-12 JSON schemas, and pure Rust WGS-84/ECEF ellipsoid geodesy (`Wgs84GeodesicSolver` Vincenty direct/inverse + 5-step Newton-Bowring `Wgs84Coord::from_ecef`). Zero I/O, zero async runtime dependencies, full `wasm32-unknown-unknown` portability. |
| **Ring 1** | `crates/sim-invariants` (Ring 1A), `crates/sim-core` (Ring 1B) | Sealed `ValidatedOrder`, `ValidatedDisaggregation`, and `ValidatedReaggregation` capability tokens, deterministic largest-remainder MORS hull/fuel/munition conservation gate, `IndexMap` ECS state, WGS-84 ellipsoid waypoint kinematics (`kinematics.rs`), `ChaCha8Rng` Hughes salvo + RK4 Lanchester Square/Linear differential combat solvers (`combat.rs`), spatial dispersion & hull-weighted centroid re-aggregation (`scale.rs`), and `(master_seed, tick_index, subsystem_tag, entity_id)` `ChaCha8Rng` stream derivation. Imports Ring 0 only. |
| **Ring 2** | `crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics` | Operational and analytical persistence adapters (PostgreSQL/PostGIS/TimescaleDB, SQLite WAL + R-Tree, DuckDB OLAP), `4/3`-Earth-curvature geodesic CPU reference viewshed & `VIEWSHED_LOS_WGSL` ABI contract (`cpu_viewshed.rs`, `dem.rs`, `shader_contract.rs`), deterministic HTN C-BML doctrine planner (`planner.rs`), and columnar DuckDB OLAP lethality & Monte Carlo sweep analytics (`analytics.rs`). `duckdb` is strictly confined to `sim-analytics` and `data-ingest`. |
| **Ring 3** | `apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client` | Native Tauri v2 desktop shell (`polemos-asset://` HTTP 206 byte-range handler + async Tokio IPC), non-root containerized Axum multiplayer gateway (`/healthz`, `/ws/sim/{run_id}`, `/api/v1/status`, `/api/v1/orders` with RBAC Perceptual Fog-of-War & loopback CORS), deterministic MIL-STD-2525E SVG symbology decoder, and React 19 C4ISR tactical console. |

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
- `CpuReferenceViewshedEngine`: `crates/sim-compute-gpu/src/cpu_viewshed.rs`
- `HtnDoctrinePlanner`: `crates/sim-ai-c2/src/planner.rs`
- `AfterActionAnalyticsEngine`: `crates/sim-analytics/src/analytics.rs`
- `CloudGatewayService`: `services/cloud-gateway/src/lib.rs`
- `GatewayRestApiRouter`: `services/cloud-gateway/src/api.rs`
- `TheaterSeedBuilder`: `services/cloud-gateway/src/theater_seed.rs`
- `DesktopTauriShell`: `apps/desktop-tauri/src/lib.rs`
- `Symbology2525eDecoder`: `packages/symbology-msdl/src/index.ts`
- `UiClientShell`: `packages/ui-client/src/App.tsx`
- `TheaterMapCop`: `packages/ui-client/src/TheaterMap.tsx`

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
        +validate_json(raw_json) ValidatedOrder
        +plan_equal_disaggregation() ValidatedDisaggregation
        +verify_reaggregation() ValidatedReaggregation
    }
    class DeterministicWorldEcs {
        <<Ring 1B: crates/sim-core/src/lib.rs>>
        -units IndexMap~u64, UnitEcsComponent~
        +apply_validated_order(ValidatedOrder)
        +disaggregate_formation(ValidatedDisaggregation)
        +reaggregate_formation(ValidatedReaggregation)
        +step_tick_with_dt(dt_s) [u8; 32]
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
    class CpuReferenceViewshedEngine {
        <<Ring 2: crates/sim-compute-gpu/src/cpu_viewshed.rs>>
        +earth_curvature_refraction_drop_m(distance_m) f64
        +evaluate_ray_los() Vec~RaySampleVisibility~
        +evaluate_viewshed_grid() ViewshedGridEvaluation
    }
    class HtnDoctrinePlanner {
        <<Ring 2: crates/sim-ai-c2/src/planner.rs>>
        +decompose_task(HtnTask) Vec~DoctrineDirective~
        +synthesize_cbml_json() String
        +plan_directive() ValidatedOrder
        +plan_task_network() Vec~ValidatedOrder~
    }
    class AfterActionAnalyticsEngine {
        <<Ring 2: crates/sim-analytics/src/analytics.rs>>
        +summarize_run_lethality(run_id) RunLethalitySummary
        +record_run_outcome(RunOutcomeRecord)
        +summarize_monte_carlo_sweep(scenario_id) MonteCarloSweepSummary
    }
    class CloudGatewayService {
        <<Ring 3: services/cloud-gateway/src/lib.rs>>
        +resolve_gateway_bind_addr()
        +serialize_world_state_frame_for_role()
        +build_gateway_router()
    }
    class GatewayRestApiRouter {
        <<Ring 3: services/cloud-gateway/src/api.rs>>
        +build_api_router()
        +GET /api/v1/status
        +POST /api/v1/orders
    }
    class DesktopTauriShell {
        <<Ring 3: apps/desktop-tauri/src/lib.rs>>
        +polemos_asset_protocol_206()
        +step_simulation_async()
    }
    class Symbology2525eDecoder {
        <<Ring 3: packages/symbology-msdl/src/index.ts>>
        +isValidSidc2525e(sidc) bool
        +describeSidc2525e(sidc) SidcDescriptor
        +renderSidc2525eSvg(sidc) string
    }
    class UiClientShell {
        <<Ring 3: packages/ui-client/src/App.tsx>>
        +C4ISR Tactical Console & PLWS Inspector
    }
    class TheaterSeedBuilder {
        <<Ring 3: services/cloud-gateway/src/theater_seed.rs>>
        +build_seeded_theater_state() GatewayAppState
    }
    class TheaterMapCop {
        <<Ring 3: packages/ui-client/src/TheaterMap.tsx>>
        +WGS-84 Suwalki COP & Vector Overlay
    }

    OrderAndConservationValidators "1" --> "1" PolemosSchemas : validates against
    DeterministicWorldEcs "1" *-- "1" WaypointKinematics : delegates maneuver
    DeterministicWorldEcs "1" *-- "1" CombatSolvers : delegates attrition
    DeterministicWorldEcs "1" *-- "1" ScaleTransitionEngine : delegates scale shift
    DeterministicWorldEcs "1" --> "1..*" OrderAndConservationValidators : requires sealed tokens
    WaypointKinematics "1" --> "1" Wgs84GeodesicSolver : Vincenty step
    CombatSolvers "1" --> "1" Wgs84GeodesicSolver : ellipsoid range
    ScaleTransitionEngine "1" --> "1" Wgs84GeodesicSolver : chord-sag-free centroid
    CpuReferenceViewshedEngine "1" --> "1" Wgs84GeodesicSolver : radial 4/3-Earth LOS
    HtnDoctrinePlanner "1" --> "1" OrderAndConservationValidators : mints sealed ValidatedOrder
    OperationalAndTelemetryStores "1" --> "1" DeterministicWorldEcs : persists telemetry
    AfterActionAnalyticsEngine "1" --> "1" OperationalAndTelemetryStores : OLAP p50/p90 & LER
    CloudGatewayService "1" *-- "1" GatewayRestApiRouter : mounts /api/v1/*
    CloudGatewayService "1" *-- "1" TheaterSeedBuilder : seeds default theater
    CloudGatewayService "1" --> "1" DeterministicWorldEcs : reads state under RwLock
    CloudGatewayService "1" --> "1" PolemosSchemas : emits PLWS FlatBuffers
    GatewayRestApiRouter "1" --> "1" OrderAndConservationValidators : gates POST /api/v1/orders
    GatewayRestApiRouter "1" --> "1" DeterministicWorldEcs : adjudicates & steps tick
    DesktopTauriShell "1" --> "1" DeterministicWorldEcs : async IPC orchestration
    UiClientShell "1" *-- "1" TheaterMapCop : renders WGS-84 COP
    UiClientShell "1" --> "1" Symbology2525eDecoder : renders 2525E SVG frames
    UiClientShell "1..*" --> "1" GatewayRestApiRouter : REST status & C-BML orders
    UiClientShell "1..*" --> "1" CloudGatewayService : WebSocket /ws/sim/:run_id
```

## 4. Multi-Actor Order Adjudication & RBAC Fog-of-War Sequence (`SE-3`)

```mermaid
sequenceDiagram
    participant Client as "UiClientShell (packages/ui-client/src/App.tsx)"
    participant HtnPlanner as "HtnDoctrinePlanner (crates/sim-ai-c2/src/planner.rs)"
    participant GatewayApi as "GatewayRestApiRouter (services/cloud-gateway/src/api.rs)"
    participant GatewayWs as "CloudGatewayService (services/cloud-gateway/src/lib.rs)"
    participant Validator as "OrderValidator (crates/sim-invariants/src/lib.rs)"
    participant WorldEcs as "DeterministicWorldEcs (crates/sim-core/src/lib.rs)"
    participant Viewshed as "CpuReferenceViewshedEngine (crates/sim-compute-gpu/src/cpu_viewshed.rs)"
    participant Analytics as "AfterActionAnalyticsEngine (crates/sim-analytics/src/analytics.rs)"

    Client->>+GatewayApi: GET /api/v1/status?role=...
    alt Missing or Unknown RBAC Role (Fail-Closed SE-4)
        GatewayApi-->>Client: HTTP 400 Bad Request (INVALID_ROLE)
    else role == WhiteCellAdjudicator
        GatewayApi->>WorldEcs: RwLock::read() active units & SHA-256
        GatewayApi-->>Client: HTTP 200 OK (WhiteCellGroundTruth + truth_entity_count)
    else Faction Role (BlueCommand | RedCommand | GreenNeutral)
        GatewayApi->>WorldEcs: RwLock::read() SHA-256 (SL-13 enforced)
        GatewayApi-->>Client: HTTP 200 OK (FactionSensorFiltered, truth_entity_count omitted)
    end
    deactivate GatewayApi

    opt AI Doctrine Task Synthesis
        HtnPlanner->>Validator: synthesize_cbml_json() + validate_json()
        Validator-->>HtnPlanner: Ok(ValidatedOrder) or Err(InvariantError)
    end

    Client->>+GatewayApi: POST /api/v1/orders?role=BlueCommand (C-BML JSON)
    GatewayApi->>+Validator: OrderValidator::validate_json(raw_json)
    alt Malformed JSON / Schema / Kinematic Violation
        Validator-->>GatewayApi: Err(InvariantError)
        GatewayApi-->>Client: HTTP 422 BAD_CBML (ECS SHA-256 Unchanged)
    else Valid C-BML Order & Authorized Faction
        Validator-->>-GatewayApi: Ok(ValidatedOrder)
        GatewayApi->>+WorldEcs: apply_validated_order(ValidatedOrder) + step_tick_with_dt(1.0)
        WorldEcs->>Viewshed: 4/3-Earth geodesic sensor LOS context (Ring 2 adapter)
        WorldEcs-->>-GatewayApi: New [u8; 32] SHA-256 + EngagementTelemetryRecord Vec
        GatewayApi-->>Client: HTTP 200 OK (ORDER_ADJUDICATED + state_sha256_hex)
    end
    deactivate GatewayApi

    WorldEcs-->>Analytics: insert_engagement(geodesic_range_m) + record_run_outcome()
    Analytics->>Analytics: summarize_run_lethality() & summarize_monte_carlo_sweep()

    Client->>+GatewayWs: GET /ws/sim/:run_id?role=BlueCommand
    GatewayWs-->>Client: HTTP 101 + Binary PLWS WorldStateFrame (FactionSensorFiltered, truth_entities omitted)
    deactivate GatewayWs
```

## 5. Five-Persona Structural Safeguards

1. **MORS Operations Research Analyst:** Enforces positive platform mass, `[0.0, 1.0]` probability and readiness bounds, non-negative magazines, exact hull/fuel/munition conservation across multi-echelon disaggregation and re-aggregation, and DuckDB `p50`/`p90` loss-exchange OLAP telemetry.
2. **Deterministic Systems Architect:** Enforces `clippy::disallowed_types` banning `std::collections::HashMap` and `std::collections::HashSet`, `clippy::float_cmp`, seeded `ChaCha8Rng` key derivation, `4/3`-Earth geodesic CPU viewshed parity, and async-only Tokio Tauri IPC commands.
3. **Geospatial & GIS Lead:** Enforces `GEOGRAPHY(PointZ, 4326)` and `GEOGRAPHY(LineStringZ, 4326)` in PostgreSQL/PostGIS, synchronized R-Tree spatial virtual tables in SQLite, MIL-STD-2525E 20-digit SIDC SVG rendering, and precomputed WGS-84 ellipsoid `geodesic_range_m` in DuckDB OLAP telemetry.
4. **Adversarial AI & Verification Lead:** Isolates all HTN and AI command planners (`HtnDoctrinePlanner`) behind `cbml_order.schema.json` and `sim_invariants::OrderValidator`, requiring a sealed `ValidatedOrder` capability token before `sim-core` mutates state.
5. **Multiplayer Netcode & Security Lead:** Enforces server-side RBAC Perceptual Fog-of-War in `services/cloud-gateway` across both FlatBuffers WebSocket frames (`truth_entities` omitted) and REST `/api/v1/status` (`truth_entity_count` omitted for non-White-Cell sessions per `SL-13`), loopback-only CORS, path-traversal sandboxing in `polemos-asset://`, and `chk_license_commercial_gate` on `dataset_provenance`.
