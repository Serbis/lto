use crate::{circuit_peri::CiruitPeri, regulator::{cc, cv, regulator::{BfbControllerState, Telemetry}}};

// Пороги напряжения на самой ячейке (после шунта)
const V_CELL_MAX: f32 = 4.20;
const V_CELL_OVP: f32 = 4.28;
const V_CELL_CV_TO_CC: f32 = 4.10;    // Откат из CV в CC при просадке под нагрузкой
const V_CELL_RECHARGE: f32 = 4.05;    // Автоперезапуск заряда из Done
const V_CELL_PRE_TO_CC: f32 = 3.00;   // Выход из предзаряда в CC
const V_CELL_CC_TO_PRE: f32 = 2.85;   // Откат в предзаряд при глубокой просадке

// Сопротивление токового шунта в Омах (0.0 если падением можно пренебречь)
//const R_SHUNT_OHM: f32 = 0.1;
//const MAX_SHUNT_COMP_V: f32 = 0.30;

const PRECHARGE_CURRENT_RATIO: f32 = 0.10;
const TERM_CURRENT_RATIO: f32 = 0.05;
const MIN_CHARGE_CURRENT: f32 = 0.05;
const MIN_TERM_CURRENT: f32 = 0.03;

// Антидребезг переходов (1 тик = 1 мс при 1000 Гц)
const PRE_TO_CC_DEBOUNCE_MS: u32 = 200;
const CC_TO_PRE_DEBOUNCE_MS: u32 = 500;
const CC_TO_CV_DEBOUNCE_MS: u32 = 100;
const CV_TO_CC_DEBOUNCE_MS: u32 = 500;
const TERM_DEBOUNCE_MS: u32 = 5_000;
const RECHARGE_DEBOUNCE_MS: u32 = 1_000;
const OVP_DEBOUNCE_MS: u32 = 20;
const OCP_DEBOUNCE_MS: u32 = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LiIonStage {
  Precharge,
  Cc,
  Cv,
  Done,
  Fault,
}

pub struct LiIonCharger {
  stage: LiIonStage,
  i_filt: f32,
  v_pre_filt: f32,
  stage_ticks: u32,
  debounce_ticks: u32,
  ovp_ticks: u32,
  ocp_ticks: u32,
  filter_initialized: bool,
}

impl LiIonCharger {
  pub const fn new() -> Self {
    Self {
      stage: LiIonStage::Precharge,
      i_filt: 0.0,
      v_pre_filt: 0.0,
      stage_ticks: 0,
      debounce_ticks: 0,
      ovp_ticks: 0,
      ocp_ticks: 0,
      filter_initialized: false,
    }
  }
  
  pub fn reset(&mut self) {
    *self = Self::new();
  }
  
  pub fn stage(&self) -> LiIonStage {
    self.stage
  }
  
  /// Косвенный расчёт падения напряжения на токовом шунте.
  // fn shunt_drop(current: f32) -> f32 {
  //   (current.max(0.0) * R_SHUNT_OHM).min(MAX_SHUNT_COMP_V)
  // }
  
  /// Основной шаг зарядки, вызываемый раз в 1 мс.
  pub fn step<'a>(
    &mut self,
    ciruit: &mut CiruitPeri<'a>,
    state: &mut BfbControllerState,
    target_current: f32,
    mptt_min: f32,
  ) -> Telemetry {
    if target_current < MIN_CHARGE_CURRENT {
      self.stage = LiIonStage::Done;
    }
    
    let nom_current: f32 = target_current.max(MIN_CHARGE_CURRENT);
    let pre_current = (nom_current * PRECHARGE_CURRENT_RATIO).max(MIN_CHARGE_CURRENT);
    
    let tm = match self.stage {
      LiIonStage::Precharge => {
        cc::correct_bfb_cc(ciruit, state, pre_current, mptt_min)
      }
      LiIonStage::Cc => {
        cc::correct_bfb_cc(ciruit, state, nom_current, mptt_min)
      }
      LiIonStage::Cv => {
        // Удерживаем V_CELL_MAX непосредственно на клеммах АКБ (после шунта)
        let v_cv_target = V_CELL_MAX;// + Self::shunt_drop(self.i_filt);
        cv::correct_bfb_cv(ciruit, state, v_cv_target, mptt_min)
      }
      LiIonStage::Done | LiIonStage::Fault => {
        // Снижаем выход MP1584 до 1.0 В; диод перед шунтом запирается,
        // а ch_pre_voltage при этом показывает реальное НРЦ батареи.
        cv::correct_bfb_cv(ciruit, state, 1.0, mptt_min)
      }
    };
    
    self.update_state(&tm, nom_current);
    tm
  }
  
  fn update_state(&mut self, tm: &Telemetry, nom_current: f32) {
    if self.stage == LiIonStage::Fault {
      return;
    }
    
    // EMA-фильтр (постоянная времени ~100 мс) — работает всегда, включая Done
    if !self.filter_initialized {
      self.i_filt = tm.ch_current;
      self.v_pre_filt = tm.out_voltage;
      self.filter_initialized = true;
    } else {
      self.i_filt = self.i_filt * 0.99 + tm.ch_current * 0.01;
      self.v_pre_filt = self.v_pre_filt * 0.99 + tm.out_voltage * 0.01;
    }
    
    let v_bat_filt = self.v_pre_filt; // - Self::shunt_drop(self.i_filt);
    let v_bat_inst = tm.out_voltage; // - Self::shunt_drop(tm.ch_current);
    let i_term = (nom_current * TERM_CURRENT_RATIO).max(MIN_TERM_CURRENT);
    
    // --- Аварийные защиты ---
    if v_bat_inst > V_CELL_OVP {
      self.ovp_ticks += 1;
      if self.ovp_ticks >= OVP_DEBOUNCE_MS {
        self.transition(LiIonStage::Fault);
        return;
      }
    } else {
      self.ovp_ticks = 0;
    }
    
    let i_ocp = (nom_current * 1.5).max(nom_current + 0.5);
    if tm.ch_current > i_ocp {
      self.ocp_ticks += 1;
      if self.ocp_ticks >= OCP_DEBOUNCE_MS {
        self.transition(LiIonStage::Fault);
        return;
      }
    } else {
      self.ocp_ticks = 0;
    }
    
    // --- Обратимые переходы между стадиями ---
    match self.stage {
      LiIonStage::Precharge => {
        if v_bat_filt >= V_CELL_MAX {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= PRE_TO_CC_DEBOUNCE_MS {
            self.transition(LiIonStage::Cv);
          }
        } else if v_bat_filt >= V_CELL_PRE_TO_CC {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= PRE_TO_CC_DEBOUNCE_MS {
            self.transition(LiIonStage::Cc);
          }
        } else {
          self.debounce_ticks = 0;
        }
      }
      
      LiIonStage::Cc => {
        if v_bat_filt >= V_CELL_MAX {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= CC_TO_CV_DEBOUNCE_MS {
            self.transition(LiIonStage::Cv);
          }
        } else if v_bat_filt < V_CELL_CC_TO_PRE {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= CC_TO_PRE_DEBOUNCE_MS {
            self.transition(LiIonStage::Precharge);
          }
        } else {
          self.debounce_ticks = 0;
        }
      }
      
      LiIonStage::Cv => {
        let v_cv_target = V_CELL_MAX; //+ Self::shunt_drop(self.i_filt);
        let cv_held = self.v_pre_filt >= (v_cv_target - 0.02);
        
        if v_bat_filt < V_CELL_CC_TO_PRE {
          // Сильная просадка под нагрузкой — сразу в предзаряд
          self.debounce_ticks += 1;
          if self.debounce_ticks >= CV_TO_CC_DEBOUNCE_MS {
            self.transition(LiIonStage::Precharge);
          }
        } else if v_bat_filt < V_CELL_CV_TO_CC {
          // Напряжение упало из-за нехватки солнца или нагрузки — возврат в CC
          self.debounce_ticks += 1;
          if self.debounce_ticks >= CV_TO_CC_DEBOUNCE_MS {
            self.transition(LiIonStage::Cc);
          }
        } else if cv_held && self.i_filt <= i_term {
          // Напряжение стабильно на полке 4.20 В, ток упал до отсечки — заряд завершён
          self.debounce_ticks += 1;
          if self.debounce_ticks >= TERM_DEBOUNCE_MS {
            self.transition(LiIonStage::Done);
          }
        } else {
          self.debounce_ticks = 0;
        }
      }
      
      LiIonStage::Done => {
        // По ch_pre_voltage при закрытом диоде видим реальное напряжение АКБ.
        // Если батарея разрядилась ниже порога возобновления — перезапускаем заряд.
        if v_bat_filt < V_CELL_PRE_TO_CC {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= RECHARGE_DEBOUNCE_MS {
            self.transition(LiIonStage::Precharge);
          }
        } else if v_bat_filt < V_CELL_RECHARGE {
          self.debounce_ticks += 1;
          if self.debounce_ticks >= RECHARGE_DEBOUNCE_MS {
            self.transition(LiIonStage::Cc);
          }
        } else {
          self.debounce_ticks = 0;
        }
      }
      
      LiIonStage::Fault => {}
    }
  }
  
  fn transition(&mut self, next: LiIonStage) {
    self.stage = next;
    self.stage_ticks = 0;
    self.debounce_ticks = 0;
  }
}