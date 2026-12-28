use crate::{circuit_peri::CiruitPeri, regulator::{pi::{self}, regulator::{BfbControllerState, Telemetry}}};
use crate::regulator::consts::*;

/// Коррекция `bfb` в режиме стабилизации напряжения (CV) с ограничением I <= 2А и MPPT
pub fn correct_bfb_cv(
  peri: &mut CiruitPeri<'_>,
  state: &mut BfbControllerState,
  target_voltage: f32,
  mptt_voltage: f32,
) -> Telemetry {
  let v_limit = target_voltage.clamp(0.0, MAX_VOLTAGE);
  pi::step_regulator(peri, state, v_limit, MAX_CURRENT, mptt_voltage)
}