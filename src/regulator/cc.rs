use crate::{circuit_peri::CiruitPeri, regulator::{pi::{self}, regulator::{BfbControllerState, Telemetry}}};
use crate::regulator::consts::*;

/// Коррекция `bfb` в режиме стабилизации тока (CC) с ограничением V <= 9В и MPPT
pub fn correct_bfb_cc(
  peri: &mut CiruitPeri<'_>,
  state: &mut BfbControllerState,
  target_current: f32,
  mptt_voltage: f32,
) -> Telemetry {
  let i_limit = target_current.clamp(0.0, MAX_CURRENT);
  pi::step_regulator(peri, state, MAX_VOLTAGE, i_limit, mptt_voltage)
}