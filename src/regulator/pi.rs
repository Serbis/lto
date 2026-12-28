use crate::regulator::consts::*;
use crate::{circuit_peri::CiruitPeri, regulator::{regulator::{BfbControllerState, Telemetry}}};

#[inline]
pub fn step_regulator(
  peri: &mut CiruitPeri<'_>,
  state: &mut BfbControllerState,
  v_limit: f32,
  i_limit: f32,
  mptt_target: f32,
) -> Telemetry {
  let voltage = peri.read_out_voltage();
  let current = peri.read_ch_current();
  let mptt_in = peri.read_mptt_voltage();
  
  // 1. Аварийная отсечка при резком скачке
  if voltage > HARD_MAX_VOLTAGE || current > HARD_MAX_CURRENT {
    state.integrator = BFB_MAX;
    peri.write_bfb_voltage(BFB_MAX);
    return Telemetry {
      out_voltage: voltage,
      ch_current: current,
      mptt_voltage: mptt_in,
      bfb_voltage: BFB_MAX,
    };
  }
  
  // 2. Ошибки всех трёх ограничений (err > 0 => нужно повысить bfb и снизить выход)
  let err_v = voltage - v_limit;
  let err_i = current - i_limit;
  let err_mptt = mptt_target - mptt_in;
  
  // 3. Побеждает контур, требующий наибольшего bfb (наименьшей мощности на выходе)
  let p_term = (KP_CV * err_v)
  .max(KP_CC * err_i)
  .max(KP_MPPT * err_mptt);
  
  let i_step = (KI_CV * err_v * DT_SEC)
  .max(KI_CC * err_i * DT_SEC)
  .max(KI_MPPT * err_mptt * DT_SEC);
  
  // 4. Anti-windup
  let tentative_out = state.integrator + p_term;
  let saturated_high = tentative_out >= BFB_MAX && i_step > 0.0;
  let saturated_low = tentative_out <= BFB_MIN && i_step < 0.0;
  
  if !saturated_high && !saturated_low {
    state.integrator = (state.integrator + i_step).clamp(BFB_MIN, BFB_MAX);
  }
  
  let bfb_out = (state.integrator + p_term).clamp(BFB_MIN, BFB_MAX);
  peri.write_bfb_voltage(bfb_out);
  
  Telemetry {
    out_voltage: voltage,
    ch_current: current,
    mptt_voltage: mptt_in,
    bfb_voltage: bfb_out,
  }
}

// fn print_telemetry(peri: &mut CiruitPeri<'_>) {
//   let ch_pre = peri.read_ch_pre_voltage();
//   let ch_current = peri.read_ch_current();
//   let mptt = peri.read_mptt_voltage();

//   info!("CH_PRE: {}v, \tCH_CURRENT: {}a, \tMPTT: {}v",
//     Display2Format(&format_args!("{:.2}", ch_pre)),
//     Display2Format(&format_args!("{:.2}", ch_current)),
//     Display2Format(&format_args!("{:.2}", mptt)),
//   );
// }