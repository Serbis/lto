use core::cell::RefCell;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
  Cc = 0x00,
  Cv = 0x01,
  LiIon1S = 0x02,
  Fail = 0xFF
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LiChargeMode {
  Precharge = 0x00,
  Cc = 0x01,
  Cv = 0x02,
  Done = 0x03,
  None = 0x04,
  Fault = 0x05
}

#[derive(Clone, Copy)]
pub struct ControlConfig {
  pub mode: Mode,
  pub target_current: f32,
  pub target_voltage: f32,
  pub mptt_min: f32,
  pub enabled: bool,
}

#[derive(Clone, Copy)]
pub struct Telemetry {
  pub out_voltage: f32,
  pub ch_current: f32,
  pub mptt_voltage: f32,
  pub bfb_voltage: f32,
  pub li_charge_mode: LiChargeMode
}

pub static CONFIG: Mutex<CriticalSectionRawMutex, RefCell<ControlConfig>> =
Mutex::new(RefCell::new(ControlConfig {
  mode: Mode::Cv,
  target_current: 0.1,
  target_voltage: 1.0,
  mptt_min: 10.5,
  enabled: false,
}));

pub static TELEMETRY: Mutex<CriticalSectionRawMutex, RefCell<Telemetry>> =
Mutex::new(RefCell::new(Telemetry {
  out_voltage: 0.0,
  ch_current: 0.0,
  mptt_voltage: 0.0,
  bfb_voltage: 3.0,
  li_charge_mode: LiChargeMode::None
}));