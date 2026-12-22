# Project Polemos -- Baseline Architecture & Platform Boundary

## 1. Executive Summary
Project Polemos is a multi-scale wargaming simulation, analysis, and C4ISR visualization platform built around a seeded, same-platform repeatable core and sealed Ring 1A validation gates across Native Desktop (Tauri v2) and Web (WASM / Cloud) runtimes. **Current status (`D-048`):** all bundled numeric values in `data/bundled/` are tagged `MODEL_PRIOR` (`Low` confidence) pending ingestion of raw upstream snapshots; no LLM adapter is wired into `ConstrainedC2Agent` yet; and no run has been validated against a historical campaign with verified empirical data.

## 2. Four-Ring Inward Dependency Architecture

| Ring | Crates / Packages | Responsibility & Constraints |
| :--- | :--- | :--- |
| **Ring 0** | `packages/schemas` (`polemos-schemas`, `@polemos/schemas`), `crates/sim-geodesy` | FlatBuffers (`.fbs`) wire schemas, C-BML, SISO MSDL & Coalition/Provenance Draft 2020-12 JSON schemas (`coalition.rs`, `coalition_scenario.rs`, `coalition_validators.rs`), 20-class 4-branch `AggregateEquipmentClass` / `ServiceBranchKind` taxonomy (`D-027`), `TheaterEngagementPosture` (`CoreSecurityCompetition` vs `PeripheryExpeditionary`, `D-029`), `SourcedValue` interval contracts (`GWS-5`), `D-023` multi-source precedence resolver, and pure Rust WGS-84/ECEF ellipsoid geodesy (`Wgs84GeodesicSolver`). Zero I/O, zero async runtime dependencies, full `wasm32-unknown-unknown` portability. |
| **Ring 1** | `crates/sim-invariants` (Ring 1A), `crates/sim-core` (Ring 1B) | Sealed `ValidatedOrder`, `ValidatedDisaggregation`, `ValidatedReaggregation`, `ValidatedCoalition` (`coalition_gate.rs`), and `ValidatedForcePackage` (`force_package_gate.rs`, including `with_expeditionary_unit_caps` for `D-029` periphery airlift/sealift bounds) capability tokens, strict conventional-only `NoWmdInvariant` gate (`wmd_gate.rs`), Hamilton largest-remainder MORS conservation gate, `IndexMap` ECS state, Ring 1B `coalition_formations.rs` (`D-026`), WGS-84 ellipsoid waypoint kinematics (`kinematics.rs`), Hughes salvo + RK4 Lanchester combat solvers (`combat.rs`), and `(master_seed, tick_index, subsystem_tag, entity_id)` `ChaCha8Rng` stream derivation. Imports Ring 0 only. |
| **Ring 2** | `crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics` | Operational and analytical persistence adapters (PostgreSQL/PostGIS/TimescaleDB, SQLite WAL + R-Tree, DuckDB OLAP with `0002_provenance_redistribution.sql` `chk_redistribution_gate`), canonical SHA-256 `FrozenForceSnapshot` across 171 sovereign profiles (`2025` & `2021` vintages; currently all numeric values `MODEL_PRIOR` per `D-048`), 10 registered Tier B catalog entries (0 numeric values verified against raw snapshots today) & 6 Tier L DuckDB CSV importers (`snapshot.rs`, `local_importers.rs`, `contiguity_mid_importers.rs`, `D-028`), `4/3`-Earth-curvature CPU viewshed (`cpu_viewshed.rs`), deterministic HTN C-BML doctrine planner (`planner.rs`, no LLM adapter yet), COW CINC & Open Composite Index + Boulding `LSG` (`cinc_and_index.rs`), and `D-019` Strategic Nuclear Deterrence + Tornado / Lempert `RDM` regret analytics (`deterrence_and_rdm.rs`, `rdm_sensitivity.rs`). `duckdb` is strictly confined to `sim-analytics` and `data-ingest`. |
| **Ring 3** | `apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client` | Native Tauri v2 desktop shell (`polemos-asset://` HTTP 206 byte-range handler, HTTPS-allowlisted multi-domain tile CSP, loopback gateway sidecar `gateway_sidecar.rs`, C4ISR icons & `Polemos.lnk`), non-root containerized Axum multiplayer & global coalition wargame gateway (24 global regional theaters `global_theaters_data.rs`, `security_competition.rs` Core vs Periphery posture resolver `/api/v1/theaters/resolve-posture`, `coherent_auto_plan.rs` multi-axis auto-select solver `/api/v1/coalitions/auto-plan`, dynamic any-dyad theaters `dyad_theater_gen.rs`, RBAC `SL-13` Fog-of-War & zero Tier L leakage), MIL-STD-2525E SVG symbology decoder, `React.lazy` Unified Executive Command Center Dashboard (`CommandCenterView.tsx`, `D-031`), and 12-Basemap Multi-Domain Cartography + Global Natural Earth Vector GIS Engine (`WorldMapViewport.tsx`, `mapCatalog.ts`, `MapStrategicOverlays.tsx`, `MapHudControls.tsx`, `D-032`). |

## 3. Domain, Store & Adapter Structural Model (`SE-3`)

Every class box below maps 1:1 to a `Test-Path`-verified workspace path:
- `PolemosSchemas`: `packages/schemas/src/lib.rs`
- `CoalitionProvenanceSchemas`: `packages/schemas/src/coalition.rs`
- `Wgs84GeodesicSolver`: `crates/sim-geodesy/src/lib.rs`
- `OrderAndConservationValidators`: `crates/sim-invariants/src/lib.rs`
- `NoWmdInvariantGate`: `crates/sim-invariants/src/wmd_gate.rs`
- `CoalitionAndForcePackageGate`: `crates/sim-invariants/src/force_package_gate.rs`
- `SealedUnitSpawnGate`: `crates/sim-invariants/src/spawn_gate.rs`
- `DeterministicWorldEcs`: `crates/sim-core/src/lib.rs`
- `WaypointKinematics`: `crates/sim-core/src/kinematics.rs`
- `CombatSolvers`: `crates/sim-core/src/combat.rs`
- `CombinedArmsAndSalvoAdjudicator`: `crates/sim-core/src/salvo_adjudicator.rs`
- `SustainmentAndRangeEnvelope`: `crates/sim-core/src/sustainment.rs`
- `ScaleTransitionEngine`: `crates/sim-core/src/scale.rs`
- `OperationalAndTelemetryStores`: `crates/data-ingest/src/lib.rs`
- `FrozenForceSnapshotStore`: `crates/data-ingest/src/snapshot.rs`
- `CpuReferenceViewshedEngine`: `crates/sim-compute-gpu/src/cpu_viewshed.rs`
- `HtnDoctrinePlanner`: `crates/sim-ai-c2/src/planner.rs`
- `AfterActionAnalyticsEngine`: `crates/sim-analytics/src/analytics.rs`
- `CincAndExistentialDeterrenceEngine`: `crates/sim-analytics/src/deterrence_and_rdm.rs`
- `OperationalCampaignTrajectory`: `crates/sim-analytics/src/campaign_trajectory.rs`
- `OperationalCampaignMonteCarlo`: `crates/sim-analytics/src/operational_campaign_mc.rs`
- `RdmAndTornadoSensitivity`: `crates/sim-analytics/src/rdm_sensitivity.rs`
- `ResearchTableAndParquetExports`: `crates/sim-analytics/src/research_export.rs`
- `HeadlessBatchSweepCli`: `crates/sim-analytics/src/bin/polemos_sweep.rs`
- `CloudGatewayService`: `services/cloud-gateway/src/lib.rs`
- `GatewayRestApiRouter`: `services/cloud-gateway/src/api.rs`
- `StrictSl13FowGuard`: `services/cloud-gateway/src/fow_guard.rs`
- `WargameCampaignApi`: `services/cloud-gateway/src/wargame_api.rs`
- `WargameSimulationEngine`: `services/cloud-gateway/src/wargame_engine.rs`
- `CoalitionGatewayApi`: `services/cloud-gateway/src/coalition_api.rs`
- `CoalitionCampaignEngine`: `services/cloud-gateway/src/coalition_engine.rs`
- `RunFowAndCoaCompare`: `services/cloud-gateway/src/run_fow_and_compare.rs`
- `ResearchExportApi`: `services/cloud-gateway/src/export_api.rs`
- `ReplicationPackageApi`: `services/cloud-gateway/src/replication_api.rs`
- `TheaterSeedBuilder`: `services/cloud-gateway/src/theater_seed.rs`
- `GlobalTheatersCatalog`: `services/cloud-gateway/src/global_theaters_data.rs`
- `SecurityCompetitionResolver`: `services/cloud-gateway/src/security_competition.rs`
- `CoherentAutoPlanSolver`: `services/cloud-gateway/src/coherent_auto_plan.rs`
- `CoherentPartyCompletion`: `services/cloud-gateway/src/coherent_party_completion.rs`
- `DesktopTauriShell`: `apps/desktop-tauri/src/lib.rs`
- `Symbology2525eDecoder`: `packages/symbology-msdl/src/index.ts`
- `UiClientShell`: `packages/ui-client/src/App.tsx`
- `CommandCenterView`: `packages/ui-client/src/CommandCenterView.tsx`
- `PartiesPickerPanel`: `packages/ui-client/src/PartiesPickerPanel.tsx`
- `CountryCombobox`: `packages/ui-client/src/CountryCombobox.tsx`
- `RosterReducer`: `packages/ui-client/src/rosterReducer.ts`
- `CampaignResultsBoard`: `packages/ui-client/src/CampaignResultsBoard.tsx`
- `CampaignEnvelopeAndCoaPanel`: `packages/ui-client/src/CampaignEnvelopeAndCoaPanel.tsx`
- `CampaignAnalyticsTypes`: `packages/ui-client/src/campaignAnalyticsTypes.ts`
- `CampaignResultsModel`: `packages/ui-client/src/campaignResultsModel.ts`
- `StaffBriefModel`: `packages/ui-client/src/staffBriefModel.ts`
- `ResultsCsvExport`: `packages/ui-client/src/resultsCsv.ts`
- `StaffBriefPanel`: `packages/ui-client/src/StaffBriefPanel.tsx`
- `ForceStatePanel`: `packages/ui-client/src/ForceStatePanel.tsx`
- `ReaderGuideDialog`: `packages/ui-client/src/ReaderGuideDialog.tsx`
- `WorldMapViewport`: `packages/ui-client/src/WorldMapViewport.tsx`
- `MultiDomainMapCatalog`: `packages/ui-client/src/mapCatalog.ts`
- `MapStrategicOverlays`: `packages/ui-client/src/MapStrategicOverlays.tsx`
- `MapHudControls`: `packages/ui-client/src/MapHudControls.tsx`

```mermaid
classDiagram
    class PolemosSchemas {
        <<Ring 0: packages/schemas/src/lib.rs>>
        +validate_cbml_order_json()
        +validate_msdl_scenario_json()
        +wire::WorldStateFrame
    }
    class CoalitionProvenanceSchemas {
        <<Ring 0: packages/schemas/src/coalition.rs>>
        +SourcedValue
        +CountryProfile
        +ForceInventory
        +DeterrencePosture
    }
    class Wgs84GeodesicSolver {
        <<Ring 0: crates/sim-geodesy/src/lib.rs>>
        +inverse_geodesic_distance_m(a, b) f64
        +direct_geodesic_point(origin, az_deg, dist_m) Wgs84Coord
        +from_ecef(ecef) Wgs84Coord
    }
    class OrderAndConservationValidators {
        <<Ring 1A: crates/sim-invariants/src/lib.rs>>
        +validate_json(raw_json) ValidatedOrder
        +plan_equal_disaggregation() ValidatedDisaggregation
        +verify_reaggregation() ValidatedReaggregation
    }
    class NoWmdInvariantGate {
        <<Ring 1A: crates/sim-invariants/src/wmd_gate.rs>>
        +enforce_conventional_only_order(order) Result
    }
    class CoalitionAndForcePackageGate {
        <<Ring 1A: crates/sim-invariants/src/force_package_gate.rs>>
        +validate_coalition() ValidatedCoalition
        +validate_force_package() ValidatedForcePackage
    }
    class DeterministicWorldEcs {
        <<Ring 1B: crates/sim-core/src/lib.rs>>
        -units IndexMap~u64, UnitEcsComponent~
        +apply_validated_order(ValidatedOrder)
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
    }
    class FrozenForceSnapshotStore {
        <<Ring 2: crates/data-ingest/src/snapshot.rs>>
        +from_embedded_bundled(year) FrozenForceSnapshot
        +apply_tier_a_inventory_json()
    }
    class CpuReferenceViewshedEngine {
        <<Ring 2: crates/sim-compute-gpu/src/cpu_viewshed.rs>>
        +evaluate_viewshed_grid() ViewshedGridEvaluation
    }
    class HtnDoctrinePlanner {
        <<Ring 2: crates/sim-ai-c2/src/planner.rs>>
        +plan_directive() ValidatedOrder
    }
    class AfterActionAnalyticsEngine {
        <<Ring 2: crates/sim-analytics/src/analytics.rs>>
        +summarize_run_lethality(run_id) RunLethalitySummary
    }
    class CincAndExistentialDeterrenceEngine {
        <<Ring 2: crates/sim-analytics/src/deterrence_and_rdm.rs>>
        +compute_open_composite_index()
        +compute_boulding_lsg_multiplier()
        +run_coalition_analytical_sweep()
    }
    class CloudGatewayService {
        <<Ring 3: services/cloud-gateway/src/lib.rs>>
        +serialize_world_state_frame_for_role()
        +build_gateway_router()
    }
    class GatewayRestApiRouter {
        <<Ring 3: services/cloud-gateway/src/api.rs>>
        +GET /api/v1/status
        +POST /api/v1/orders
    }
    class WargameCampaignApi {
        <<Ring 3: services/cloud-gateway/src/wargame_api.rs>>
        +GET /api/v1/cop
        +POST /api/v1/step
    }
    class WargameSimulationEngine {
        <<Ring 3: services/cloud-gateway/src/wargame_engine.rs>>
        +recompute_sensor_fow_tracks()
        +enqueue_ai_opponent_orders()
    }
    class CoalitionGatewayApi {
        <<Ring 3: services/cloud-gateway/src/coalition_api.rs>>
        +GET /api/v1/countries
        +POST /api/v1/scenarios/coalition
        +POST /api/v1/adjudication/override
    }
    class CoalitionCampaignEngine {
        <<Ring 3: services/cloud-gateway/src/coalition_engine.rs>>
        +execute_coalition_campaign()
        +apply_rflex_adjudication_override()
    }
    class ReplicationPackageApi {
        <<Ring 3: services/cloud-gateway/src/replication_api.rs>>
        +GET /api/v1/runs/:id/replication-package
        +POST /api/v1/runs/replicate
    }
    class TheaterSeedBuilder {
        <<Ring 3: services/cloud-gateway/src/theater_seed.rs>>
        +build_seeded_theater_state() GatewayAppState
    }
    class GlobalTheatersCatalog {
        <<Ring 3: services/cloud-gateway/src/global_theaters_data.rs>>
        +list_24_global_theaters()
        +build_extended_global_theater()
    }
    class SecurityCompetitionResolver {
        <<Ring 3: services/cloud-gateway/src/security_competition.rs>>
        +resolve_dyad_security_competition_and_posture()
        +apply_periphery_expeditionary_posture()
    }
    class CoherentAutoPlanSolver {
        <<Ring 3: services/cloud-gateway/src/coherent_auto_plan.rs>>
        +solve_coherent_auto_plan() CoherentAutoPlanResp
    }
    class CoherentPartyCompletion {
        <<Ring 3: services/cloud-gateway/src/coherent_party_completion.rs>>
        +complete_parties_around_pins() CompletedParties
        +canonical_side_seed_key() String
    }
    class DesktopTauriShell {
        <<Ring 3: apps/desktop-tauri/src/lib.rs>>
        +polemos_asset_protocol_206()
    }
    class Symbology2525eDecoder {
        <<Ring 3: packages/symbology-msdl/src/index.ts>>
        +renderSidc2525eSvg(sidc) string
    }
    class UiClientShell {
        <<Ring 3: packages/ui-client/src/App.tsx>>
        +React.lazy Executive Command Center Shell (D-031)
    }
    class CommandCenterView {
        <<Ring 3: packages/ui-client/src/CommandCenterView.tsx>>
        +Phase-Aware Setup -> Run -> Analyze Dashboard (D-033)
    }
    class PartiesPickerPanel {
        <<Ring 3: packages/ui-client/src/PartiesPickerPanel.tsx>>
        +SG-1..SG-9 Safeguards + Union Alliances + Provenance Chips
    }
    class CountryCombobox {
        <<Ring 3: packages/ui-client/src/CountryCombobox.tsx>>
        +WAI-ARIA 1.2 Combobox + useDialogFocusTrap()
    }
    class RosterReducer {
        <<Ring 3: packages/ui-client/src/rosterReducer.ts>>
        +applyRosterAction(state, action) RosterState
    }
    class CampaignResultsBoard {
        <<Ring 3: packages/ui-client/src/CampaignResultsBoard.tsx>>
        +Commander's Summary + Run-Frequency Odds + Estimate vs Playthrough Losses (D-034 / D-036)
    }
    class CampaignResultsModel {
        <<Ring 3: packages/ui-client/src/campaignResultsModel.ts>>
        +buildCampaignResultsSummary(run, cop, countries) CampaignResultsSummary
    }
    class StaffBriefModel {
        <<Ring 3: packages/ui-client/src/staffBriefModel.ts>>
        +buildStaffBrief(inputs) StaffBrief
        +fmtHPlus(seconds) string
        +wilson95(k, n) interval
    }
    class ResultsCsvExport {
        <<Ring 3: packages/ui-client/src/resultsCsv.ts>>
        +buildResultsCsv(inputs) string
    }
    class StaffBriefPanel {
        <<Ring 3: packages/ui-client/src/StaffBriefPanel.tsx>>
        +BLUF Staff Summary + Print + Copy as Text (D-036)
    }
    class ForceStatePanel {
        <<Ring 3: packages/ui-client/src/ForceStatePanel.tsx>>
        +Observed Doctrine, Phase, FLOT, Readiness, Munitions & Branch Losses (D-036)
    }
    class ReaderGuideDialog {
        <<Ring 3: packages/ui-client/src/ReaderGuideDialog.tsx>>
        +Loads static public/reader-guide.json (D-036)
    }
    class WorldMapViewport {
        <<Ring 3: packages/ui-client/src/WorldMapViewport.tsx>>
        +12-Basemap Retina/Overzoom & Natural Earth Vector COP
    }
    class MultiDomainMapCatalog {
        <<Ring 3: packages/ui-client/src/mapCatalog.ts>>
        +BASEMAP_CATALOG + computeTileGrid() + greatCircleSegments()
    }
    class MapStrategicOverlays {
        <<Ring 3: packages/ui-client/src/MapStrategicOverlays.tsx>>
        +Sovereignty Polygons + Boulding LSG Arcs + 14 Chokepoints + Ruler
    }
    class MapHudControls {
        <<Ring 3: packages/ui-client/src/MapHudControls.tsx>>
        +12-Map Selector + GIS Popover + Scale Bar + World Mini-Map
    }

    OrderAndConservationValidators "1" --> "1" PolemosSchemas : validates against
    OrderAndConservationValidators "1" *-- "1" NoWmdInvariantGate : enforces conventional-only
    CoalitionAndForcePackageGate "1" --> "1" CoalitionProvenanceSchemas : validates SourcedValue & Hamilton shares
    CoalitionAndForcePackageGate "1" --> "1" NoWmdInvariantGate : screens SSN vs SSBN
    DeterministicWorldEcs "1" *-- "1" WaypointKinematics : delegates maneuver
    DeterministicWorldEcs "1" *-- "1" CombatSolvers : delegates attrition
    DeterministicWorldEcs "1" *-- "1" ScaleTransitionEngine : delegates scale shift
    DeterministicWorldEcs "1" --> "1..*" OrderAndConservationValidators : requires sealed tokens
    FrozenForceSnapshotStore "1" --> "1" CoalitionProvenanceSchemas : hashes Tier B/L/A roster
    CincAndExistentialDeterrenceEngine "1" --> "1" Wgs84GeodesicSolver : Boulding Vincenty LSG
    CincAndExistentialDeterrenceEngine "1" --> "1" CoalitionProvenanceSchemas : D-019 deterrence & RDM
    CloudGatewayService "1" *-- "1" GatewayRestApiRouter : mounts /api/v1/*
    CloudGatewayService "1" *-- "1" WargameCampaignApi : mounts theater/cop/step/deploy
    CloudGatewayService "1" *-- "1" CoalitionGatewayApi : mounts coalition/countries/RFLEX
    CloudGatewayService "1" *-- "1" TheaterSeedBuilder : seeds 4 multi-domain theaters
    CoalitionGatewayApi "1" *-- "1" ReplicationPackageApi : mounts UC-5 replication
    CoalitionGatewayApi "1" --> "1" CoherentAutoPlanSolver : solves coherent multi-axis auto-plan
    CoherentAutoPlanSolver "1" --> "1" CoherentPartyCompletion : SG-8 canonical seed & SG-9 ally pins
    CoherentAutoPlanSolver "1" --> "1" SecurityCompetitionResolver : calibrates Core vs Periphery lift
    CoalitionGatewayApi "1" --> "1" CoalitionCampaignEngine : runs campaign & sweep
    CoalitionCampaignEngine "1" --> "1" FrozenForceSnapshotStore : loads 171-state 2025/2021 snapshots
    CoalitionCampaignEngine "1" --> "1" SecurityCompetitionResolver : resolves Core vs Periphery posture
    SecurityCompetitionResolver "1" --> "1" GlobalTheatersCatalog : selects from 24 global theaters
    CoalitionCampaignEngine "1" --> "1" CoalitionAndForcePackageGate : mints sealed force package
    CoalitionCampaignEngine "1" --> "1" CincAndExistentialDeterrenceEngine : computes D-019 shadow & RDM
    CoalitionCampaignEngine "1" --> "1" DeterministicWorldEcs : adjudicates coalition units
    WargameCampaignApi "1" --> "1" WargameSimulationEngine : radar FoW & AI ticks
    WargameSimulationEngine "1" --> "1" HtnDoctrinePlanner : conventional OPFOR orders
    DesktopTauriShell "1" --> "1" DeterministicWorldEcs : async IPC orchestration
    UiClientShell "1" *-- "1" CommandCenterView : lazy chunk (D-031 / D-033)
    CommandCenterView "1" *-- "1" PartiesPickerPanel : Who is fighting? picker
    PartiesPickerPanel "1" *-- "1..*" CountryCombobox : WAI-ARIA country search
    PartiesPickerPanel "1" --> "1" RosterReducer : SG-1..SG-9 state machine
    CommandCenterView "1" *-- "1" CampaignResultsBoard : center-stage results & losses
    CampaignResultsBoard "1" --> "1" CampaignResultsModel : reads outcome shares, loss ranges & observed playthrough
    CampaignResultsModel "1" --> "1" StaffBriefModel : builds BLUF brief from sweep report & live_outcome
    CampaignResultsBoard "1" *-- "1" StaffBriefPanel : commander's summary
    CampaignResultsBoard "1" *-- "0..1" ForceStatePanel : shown when the gateway reports live_outcome
    CommandCenterView "1" *-- "1" ReaderGuideDialog : reader's guide (static asset)
    CommandCenterView "1" --> "1" ResultsCsvExport : research results CSV
    ResultsCsvExport "1" --> "1" StaffBriefModel : run counts & 95% ranges
    CommandCenterView "1" *-- "1" WorldMapViewport : live H-hour unfolding geographic COP
    WorldMapViewport "1" --> "1" MultiDomainMapCatalog : resolves 12 basemaps & geodesic arcs
    WorldMapViewport "1" *-- "1" MapStrategicOverlays : renders sovereignty, LSG arcs & chokepoints
    WorldMapViewport "1" *-- "1" MapHudControls : renders GIS controls, scale & mini-map
    WorldMapViewport "1" --> "1" Symbology2525eDecoder : renders 2525E SVG frames
    CommandCenterView "1..*" --> "1" CoalitionGatewayApi : coherent auto-plan & live unfolding REST
    CommandCenterView "1..*" --> "1" ReplicationPackageApi : UC-5 same-platform seeded replay
```

## 4. Coalition Validation, `D-019` Deterrence Shadow, `NoWmdInvariant` & Seeded Replay Sequence (`SE-3`)

```mermaid
sequenceDiagram
    participant LabUI as "CommandCenterView (packages/ui-client/src/CommandCenterView.tsx)"
    participant CoalApi as "CoalitionGatewayApi (services/cloud-gateway/src/coalition_api.rs)"
    participant ReplApi as "ReplicationPackageApi (services/cloud-gateway/src/replication_api.rs)"
    participant Snap as "FrozenForceSnapshotStore (crates/data-ingest/src/snapshot.rs)"
    participant Gate as "CoalitionAndForcePackageGate + NoWmdInvariant (crates/sim-invariants/src/force_package_gate.rs)"
    participant WorldEcs as "DeterministicWorldEcs (crates/sim-core/src/lib.rs)"
    participant DetRdm as "CincAndExistentialDeterrenceEngine (crates/sim-analytics/src/deterrence_and_rdm.rs)"

    LabUI->>+CoalApi: POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator
    CoalApi->>Snap: Load canonical 2025 or 2021 FrozenForceSnapshot + optional Tier A cited JSON
    CoalApi->>+Gate: validate_coalition() + validate_force_package()
    alt Disjointness Violation, Over-Commitment > 1.0, or SSBN/ICBM/Nuclear SKU (NoWmdInvariant)
        Gate-->>CoalApi: Err(ProhibitedWmdPlatform | CoalitionInvariantError)
        CoalApi-->>LabUI: HTTP 422 WMD_PROHIBITED / COALITION_INVALID
    else Valid Conventional Coalition (SSN/CVN Allowed by Class Code)
        Gate-->>-CoalApi: Ok((ValidatedCoalition, ValidatedForcePackage))
        CoalApi->>WorldEcs: Spawn conserved multi-nation ECS units + step N campaign ticks (ChaCha8Rng)
        WorldEcs-->>CoalApi: Deterministic final_state_sha256
        CoalApi->>+DetRdm: run_coalition_analytical_sweep(side_a, side_b, master_seed, mc_runs)
        Note over DetRdm: D-019 (model assumption): Nuclear-backed side crossing existential_threat_threshold enters ExistentialDeterrenceStandoff
        DetRdm-->>-CoalApi: Regime probabilities + Escalation Shadow + Tornado + Lempert RDM Regret
        CoalApi-->>LabUI: HTTP 200 OK (CoalitionRunRecord + AssumptionLedger + Markdown AAR)
    end
    deactivate CoalApi

    LabUI->>+ReplApi: GET /api/v1/runs/:run_id/replication-package?role=WhiteCellAdjudicator
    ReplApi-->>-LabUI: HTTP 200 OK (White-Cell only per SL-13 / D-045; SHA-256 receipts only, zero Tier L rows per GWS-2)

    LabUI->>+ReplApi: POST /api/v1/runs/replicate?role=WhiteCellAdjudicator (ReplicationPackageDto)
    ReplApi->>WorldEcs: Replay scenario + master_seed on clean peer state + verify bundled_snapshot_sha256_hex
    ReplApi-->>-LabUI: HTTP 200 OK (bit_identical = true, snapshot_sha256_matched = true)
```

## 5. Six-Persona Structural Safeguards (`D-022`)

1. **Persona 1 -- MORS Operations Research Analyst:** Enforces positive platform mass, `[0.0, 1.0]` probability and readiness bounds, non-negative magazines, exact Hamilton largest-remainder hull/fuel/munition conservation across multi-echelon disaggregation, re-aggregation, and multi-front coalition allocation, and DuckDB `p50`/`p90` loss-exchange OLAP telemetry.
2. **Persona 2 -- Deterministic Systems Architect:** Enforces `clippy::disallowed_types` banning `std::collections::HashMap` and `std::collections::HashSet`, `clippy::float_cmp`, seeded `ChaCha8Rng` key derivation (note `D-048`: `sim-geodesy` uses `std` trig without pinned `libm`, so repeatability is same-platform, not guaranteed cross-OS/`wasm32` bit-identity; `compute_world_sha256` covers core unit state only), canonical SHA-256 `FrozenForceSnapshot` hashing, `React.lazy` initial/total JS bundle ratchets (`D-018`), and async-only Tokio Tauri IPC commands.
3. **Persona 3 -- Geospatial & GIS Lead:** Enforces `GEOGRAPHY(PointZ, 4326)` and `GEOGRAPHY(LineStringZ, 4326)` in PostgreSQL/PostGIS, synchronized R-Tree spatial virtual tables in SQLite, Boulding (`1962`) WGS-84 Vincenty Loss-of-Strength Gradients, MIL-STD-2525E 20-digit SIDC SVG rendering, and precomputed ellipsoid `geodesic_range_m` in DuckDB OLAP telemetry.
4. **Persona 4 -- Invariant Gate & Adversarial C2 Testing Lead:** Isolates deterministic HTN command planners (`HtnDoctrinePlanner`, `DeterministicHtnAdapter`; no LLM adapter implemented yet) and coalition builders behind Draft 2020-12 JSON Schemas, `NoWmdInvariant` (`SSN` passes, `SSBN` rejected), `OrderValidator`, and `CoalitionValidator`, requiring sealed capability tokens before `sim-core` mutates state. Tested via unit, integration, and `proptest` fuzz suites (not SMT or formal theorem proving).
5. **Persona 5 -- Multiplayer Netcode & Security Lead:** Enforces server-side RBAC Perceptual Fog-of-War in `services/cloud-gateway` across FlatBuffers WebSocket frames (`truth_entities` omitted), REST `/api/v1/status` & `/api/v1/cop` (`SL-13`), honest-seminar unauthenticated `?role=` selection (`D-045` `A1`), White-Cell-only `RFLEX` and `/replication-package` gating (`403` for non-White-Cell), ephemeral anonymous classroom role tokens (`D-021` / `GWS-9` zero PII), and path-traversal sandboxing in `polemos-asset://`.
6. **Persona 6 -- Academic Methods and Data-Licensing Reviewer (`D-022`, revised `D-048`):** Enforces academic non-commercial posture (`commercial_build_allowed = FALSE`, `D-016` / `SL-15`), `chk_redistribution_gate` across PostgreSQL/SQLite/DuckDB, `tools/check-license-leaks.mjs` (`GWS-2` zero Tier L bytes in git or replication packages), `tools/check-provenance-integrity.mjs` (`D-048`: blocks non-`MODEL_PRIOR` bundled claims without pinned raw upstream snapshot files), mandatory `SourcedValue` schema fields (`GWS-5`), deterministic multi-source precedence without silent averaging (`D-023` / `GWS-8`), `D-019` (a model assumption of this tool) existential deterrence war-termination modeling, and exploratory uncertainty distributions (`Dewar CB-399` / `Lempert MR-1626`). No historical empirical validation against real campaign data has been performed.
