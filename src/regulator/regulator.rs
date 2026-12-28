use embassy_time::{Duration, Ticker};

use crate::circuit_peri::CiruitPeri;
use crate::regulator::li_ion::LiIonCharger;
use crate::regulator::{cc, consts::*, cv};
use crate::state;

pub struct BfbControllerState {
  pub integrator: f32,
}

impl BfbControllerState {
    pub const fn new() -> Self {
        Self {
            integrator: BFB_MAX,
        }
    }

    pub fn reset(&mut self) {
        self.integrator = BFB_MAX;
    }
}

impl Default for BfbControllerState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Default)]
pub struct Telemetry {
    pub out_voltage: f32,
    pub ch_current: f32,
    pub mptt_voltage: f32,
    pub bfb_voltage: f32,
}


pub async fn regulate<'a>(mut ciruit: CiruitPeri<'a>) {
  let mut state = BfbControllerState::new();
  let mut ticker = Ticker::every(Duration::from_hz(1000));
  let mut prev_mode: Option<state::Mode> = None;
  let mut charger = LiIonCharger::new();
    
  loop {
    let cfg = state::CONFIG.lock(|c| *c.borrow());

    if cfg.mode == state::Mode::LiIon1S && prev_mode != Some(state::Mode::LiIon1S) {
      charger.reset();
    }
    prev_mode = Some(cfg.mode);
    
    let tm: Telemetry = match cfg.mode {
      state::Mode::Cc => {
        cc::correct_bfb_cc(&mut ciruit, &mut state, cfg.target_current, cfg.mptt_min)
      },
      state::Mode::Cv => {
        cv::correct_bfb_cv(&mut ciruit, &mut state, cfg.target_voltage,cfg.mptt_min)
      },
      state::Mode::LiIon1S => {
        charger.step(&mut ciruit, &mut state, cfg.target_current, cfg.mptt_min)
      }
      state::Mode::Fail => {
        cv::correct_bfb_cv(&mut ciruit, &mut state, 1.0,cfg.mptt_min)
      },
    };
    
    
    state::TELEMETRY.lock(|g| {
      let mut telemetry: core::cell::RefMut<'_, state::Telemetry> = g.borrow_mut();
      telemetry.mptt_voltage = tm.mptt_voltage;
      telemetry.ch_current = tm.ch_current;
      telemetry.out_voltage = tm.out_voltage;


      if cfg.mode == state::Mode::LiIon1S {
        telemetry.li_charge_mode = match charger.stage() {
            super::li_ion::LiIonStage::Precharge => state::LiChargeMode::Precharge,
            super::li_ion::LiIonStage::Cc => state::LiChargeMode::Cc,
            super::li_ion::LiIonStage::Cv => state::LiChargeMode::Cv,
            super::li_ion::LiIonStage::Done => state::LiChargeMode::Done,
            super::li_ion::LiIonStage::Fault => state::LiChargeMode::Fault,
        };
      } else {
        telemetry.li_charge_mode = state::LiChargeMode::None;
      }
    });
    
    ticker.next().await;
  }
}