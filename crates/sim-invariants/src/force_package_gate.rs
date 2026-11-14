//! Ring 1A Sealed Multi-Front Force Package & Largest-Remainder Conservation Gate (`GW-T02`).

use crate::coalition_gate::{CoalitionInvariantError, ValidatedCoalition};
use crate::wmd_gate::is_prohibited_wmd_identifier;
use crate::SealedCapabilityToken;
use polemos_schemas::{verify_sourced_value_bounds, AggregateEquipmentClass, ForceInventory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Conserved integer force allocation for a single `(faction_id, iso3, front_id, equipment_class)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocatedFrontForce {
    pub faction_id: u16,
    pub side_id: String,
    pub iso3: String,
    pub front_id: String,
    pub equipment_class: AggregateEquipmentClass,
    pub platform_label: String,
    pub available_ready_units: u32,
    pub allocated_units: u32,
}

/// Sealed capability token proving national inventories, WMD screening, and multi-front conservation hold.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedForcePackage {
    allocations: Vec<AllocatedFrontForce>,
    _seal: SealedCapabilityToken,
}

impl ValidatedForcePackage {
    pub fn allocations(&self) -> &[AllocatedFrontForce] {
        &self.allocations
    }

    /// Returns a derived `ValidatedForcePackage` applying strict upper-bound caps (`capped <= allocated_units`)
    /// such as expeditionary airlift/sealift limits in periphery theaters (`D-029`), preserving Ring 1A conservation.
    pub fn with_expeditionary_unit_caps(
        &self,
        max_units_by_member_class: &BTreeMap<(String, AggregateEquipmentClass), u32>,
    ) -> Self {
        let allocations = self
            .allocations
            .iter()
            .map(|a| {
                let mut next = a.clone();
                if let Some(&cap) =
                    max_units_by_member_class.get(&(a.iso3.clone(), a.equipment_class))
                {
                    next.allocated_units = next.allocated_units.min(cap);
                }
                next
            })
            .collect();
        Self {
            allocations,
            _seal: SealedCapabilityToken(()),
        }
    }
}

fn parse_equipment_class(raw: &str) -> Result<AggregateEquipmentClass, CoalitionInvariantError> {
    let matched = match raw {
        "MainBattleTank" | "CLS-MBT" => Some(AggregateEquipmentClass::MainBattleTank),
        "InfantryFightingVehicleApc" | "CLS-IFV-APC" => {
            Some(AggregateEquipmentClass::InfantryFightingVehicleApc)
        }
        "MotorizedLightInfantry" | "CLS-INF-BDE" => {
            Some(AggregateEquipmentClass::MotorizedLightInfantry)
        }
        "SelfPropelledArtillery" | "CLS-SP-ARTY" => {
            Some(AggregateEquipmentClass::SelfPropelledArtillery)
        }
        "MultipleLaunchRocketSystem" | "CLS-MLRS" => {
            Some(AggregateEquipmentClass::MultipleLaunchRocketSystem)
        }
        "ShortMediumRangeSam" | "CLS-SHORAD-MRSAM" => {
            Some(AggregateEquipmentClass::ShortMediumRangeSam)
        }
        "LongRangeSam" | "CLS-LRSAM" => Some(AggregateEquipmentClass::LongRangeSam),
        "ConventionalTheaterMissileEw" | "CLS-CONV-SRBM-EW" => {
            Some(AggregateEquipmentClass::ConventionalTheaterMissileEw)
        }
        "MultiroleFighter" | "CLS-FIGHTER" => Some(AggregateEquipmentClass::MultiroleFighter),
        "StrikeBomberConventional" | "CLS-STRIKE-CONV" => {
            Some(AggregateEquipmentClass::StrikeBomberConventional)
        }
        "AttackHelicopter" | "CLS-ATK-HELO" => Some(AggregateEquipmentClass::AttackHelicopter),
        "ArmedUcavDroneWing" | "CLS-UCAV-ISR" => Some(AggregateEquipmentClass::ArmedUcavDroneWing),
        "AewAndIsrAircraft" | "CLS-AEW-ISR" => Some(AggregateEquipmentClass::AewAndIsrAircraft),
        "TankerTransportAircraft" | "CLS-TANKER-LIFT" => {
            Some(AggregateEquipmentClass::TankerTransportAircraft)
        }
        "AircraftCarrier" | "CLS-CV-CVN" => Some(AggregateEquipmentClass::AircraftCarrier),
        "CruiserDestroyer" | "CLS-CG-DDG" => Some(AggregateEquipmentClass::CruiserDestroyer),
        "FrigateCorvette" | "CLS-FFG-FSG" => Some(AggregateEquipmentClass::FrigateCorvette),
        "AmphibiousSealiftShip" | "CLS-AMPHIB-LIFT" => {
            Some(AggregateEquipmentClass::AmphibiousSealiftShip)
        }
        "AttackSubmarineDiesel" | "CLS-SSK" => Some(AggregateEquipmentClass::AttackSubmarineDiesel),
        "AttackSubmarineNuclearPowered" | "CLS-SSN" => {
            Some(AggregateEquipmentClass::AttackSubmarineNuclearPowered)
        }
        _ => None,
    };
    if let Some(eq) = matched {
        if is_prohibited_wmd_identifier(eq.class_code()) {
            return Err(CoalitionInvariantError::ProhibitedWmdPlatform(
                eq.class_code().to_string(),
            ));
        }
        return Ok(eq);
    }
    if is_prohibited_wmd_identifier(raw) {
        return Err(CoalitionInvariantError::ProhibitedWmdPlatform(
            raw.to_string(),
        ));
    }
    Err(CoalitionInvariantError::UnknownEquipmentClass(
        raw.to_string(),
    ))
}

const PPB_SCALE: u128 = 1_000_000_000;
const PPB_SCALE_SQ: u128 = PPB_SCALE * PPB_SCALE;

pub(crate) fn build_validated_force_package(
    coalition: &ValidatedCoalition,
    inventories: &[ForceInventory],
) -> Result<ValidatedForcePackage, CoalitionInvariantError> {
    let mut inv_map: BTreeMap<(String, AggregateEquipmentClass), (u32, String)> = BTreeMap::new();
    for inv in inventories {
        for entry in &inv.entries {
            if is_prohibited_wmd_identifier(&entry.platform_label)
                || is_prohibited_wmd_identifier(entry.equipment_class.class_code())
            {
                return Err(CoalitionInvariantError::ProhibitedWmdPlatform(
                    entry.platform_label.clone(),
                ));
            }
            verify_sourced_value_bounds(&entry.inventory_count)?;
            verify_sourced_value_bounds(&entry.readiness_rate)?;
            if entry.inventory_count.low < 0.0
                || entry.inventory_count.value > 1_000_000_000.0
                || entry.readiness_rate.low < 0.0
                || entry.readiness_rate.high > 1.0
            {
                return Err(CoalitionInvariantError::InvalidCommitmentShare {
                    iso3: inv.iso3.clone(),
                    front_id: "INVENTORY".to_string(),
                    share: entry.readiness_rate.value,
                });
            }
            let inv_ppb = (entry.inventory_count.value * 1_000_000_000.0).round() as u128;
            let rdy_ppb = (entry.readiness_rate.value * 1_000_000_000.0).round() as u128;
            let ready = ((inv_ppb * rdy_ppb) / PPB_SCALE_SQ) as u32;
            inv_map.insert(
                (inv.iso3.clone(), entry.equipment_class),
                (ready, entry.platform_label.clone()),
            );
        }
    }

    type GroupKey = (String, AggregateEquipmentClass);
    type FrontEntry = (u16, String, String, u128, f64);
    let mut grouped: BTreeMap<GroupKey, Vec<FrontEntry>> = BTreeMap::new();

    for side in coalition.sides() {
        for c in &side.commitments {
            if !side.members.contains(&c.iso3) {
                return Err(CoalitionInvariantError::CommitmentMemberMismatch {
                    side_id: side.side_id.clone(),
                    iso3: c.iso3.clone(),
                });
            }
            let eq_class = parse_equipment_class(&c.equipment_class)?;
            if c.front_id.trim().is_empty()
                || !c.committed_share.is_finite()
                || !(0.0..=1.0).contains(&c.committed_share)
            {
                return Err(CoalitionInvariantError::InvalidCommitmentShare {
                    iso3: c.iso3.clone(),
                    front_id: c.front_id.clone(),
                    share: c.committed_share,
                });
            }
            let share_ppb = (c.committed_share * 1_000_000_000.0).round() as u128;
            let bucket = grouped.entry((c.iso3.clone(), eq_class)).or_default();
            if let Some(existing) = bucket.iter_mut().find(|x| x.2 == c.front_id) {
                existing.3 += share_ppb;
                existing.4 += c.committed_share;
            } else {
                bucket.push((
                    side.faction_id,
                    side.side_id.clone(),
                    c.front_id.clone(),
                    share_ppb,
                    c.committed_share,
                ));
            }
        }
    }

    let mut allocations = Vec::new();
    for ((iso3, eq_class), mut fronts) in grouped {
        let class_name = format!("{eq_class:?}");
        let Some((ready_units, label)) = inv_map.get(&(iso3.clone(), eq_class)).cloned() else {
            return Err(CoalitionInvariantError::MissingForceInventory { iso3, class_name });
        };
        fronts.sort_by(|a, b| a.2.cmp(&b.2));
        let total_ppb: u128 = fronts.iter().map(|f| f.3).sum();
        let total_raw: f64 = fronts.iter().map(|f| f.4).sum();
        if total_ppb > PPB_SCALE || total_raw > 1.0 + 1e-9 {
            return Err(CoalitionInvariantError::OverCommitmentViolation {
                iso3,
                class_name,
                total_share: total_raw,
            });
        }
        let target_total = ((u128::from(ready_units) * total_ppb) / PPB_SCALE) as u32;
        if target_total == 0 || total_ppb == 0 {
            for (fac, sid, fid, _, _) in fronts {
                allocations.push(AllocatedFrontForce {
                    faction_id: fac,
                    side_id: sid,
                    iso3: iso3.clone(),
                    front_id: fid,
                    equipment_class: eq_class,
                    platform_label: label.clone(),
                    available_ready_units: ready_units,
                    allocated_units: 0,
                });
            }
            continue;
        }
        let mut quotas: Vec<(usize, u32, u128)> = fronts
            .iter()
            .enumerate()
            .map(|(idx, f)| {
                let num = u128::from(target_total) * f.3;
                let fl = (num / total_ppb) as u32;
                let rem_num = num % total_ppb;
                (idx, fl, rem_num)
            })
            .collect();
        let sum_floor: u32 = quotas.iter().map(|q| q.1).sum();
        let rem = target_total.saturating_sub(sum_floor) as usize;
        quotas.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| fronts[a.0].2.cmp(&fronts[b.0].2))
        });
        for slot in quotas.iter_mut().take(rem) {
            slot.1 += 1;
        }
        quotas.sort_by_key(|q| q.0);
        for ((fac, sid, fid, _, _), (_, units, _)) in fronts.into_iter().zip(quotas) {
            allocations.push(AllocatedFrontForce {
                faction_id: fac,
                side_id: sid,
                iso3: iso3.clone(),
                front_id: fid,
                equipment_class: eq_class,
                platform_label: label.clone(),
                available_ready_units: ready_units,
                allocated_units: units,
            });
        }
    }
    Ok(ValidatedForcePackage {
        allocations,
        _seal: SealedCapabilityToken(()),
    })
}
