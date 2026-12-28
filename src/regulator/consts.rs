// Regulator sampling step
pub const DT_SEC: f32 = 0.001;

// Maximum voltage for CV mode
pub const MAX_VOLTAGE: f32 = 9.0;

// Maximum current for CC mode
pub const MAX_CURRENT: f32 = 2.0;

// Emergency levels V and I for all modes
pub const HARD_MAX_VOLTAGE: f32 = 9.2;
pub const HARD_MAX_CURRENT: f32 = 2.15;

// Maximum levels of buck fb inject DAC
pub const BFB_MIN: f32 = 0.40;
pub const BFB_MAX: f32 = 3.30;

// PI coefficents
// pub const KP_CC: f32 = 0.25;
// pub const KI_CC: f32 = 15.0;
pub const KP_CC: f32 = 0.02;
pub const KI_CC: f32 = 3.0;

pub const KP_CV: f32 = 0.08;
pub const KI_CV: f32 = 5.0;

pub const KP_MPPT: f32 = 0.12;
pub const KI_MPPT: f32 = 8.0;