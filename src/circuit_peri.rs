use ch32_hal::adc::{Adc, Pga, SampleTime};
use ch32_hal::dac::{DacChannel, Value};
use ch32_hal::{peripherals};
use ch32_hal::Peri;

pub struct CiruitPeri<'a> {
  pub adc1: Adc<'a, peripherals::ADC1>,
  pub adc2: Adc<'a, peripherals::ADC2>,
  pub dac1: DacChannel<'a, peripherals::DAC1, 1, peripherals::DMA2_CH3>,
  pub adc_ch_pre_pin: Peri<'a, peripherals::PA1>,
  pub adc_ch_diff_pin: Peri<'a, peripherals::PA2>,
  pub adc_mptt_pin: Peri<'a, peripherals::PA3>
}

impl <'a> CiruitPeri <'a>{
  pub fn read_out_voltage(&mut self) -> f32 {
    let shunt = self.read_ch_current() * 0.1;
    let ch_pre_raw = self.adc1.convert(&mut self.adc_ch_pre_pin, SampleTime::CYCLES239_5, Pga::X1);
    ((ch_pre_raw as f32 * 3.3) / 4096.00 * 4.0) - shunt
  }

  pub fn read_ch_current(&mut self) -> f32 {
    let ch_diff_raw = self.adc1.convert(&mut self.adc_ch_diff_pin, SampleTime::CYCLES239_5, Pga::X1);
    ((ch_diff_raw as f32 * 3.3) / 4096.00) / 2.0
  }

  pub fn read_mptt_voltage(&mut self) -> f32 {
    let ch_mptt_raw = self.adc2.convert(&mut self.adc_mptt_pin, SampleTime::CYCLES239_5, Pga::X1);
    (ch_mptt_raw as f32 * 3.3) / 4096.00 * 4.0
  }

  pub fn write_bfb_voltage(&mut self, voltage: f32) {
    let raw = (voltage / 3.3) * 4095 as f32;
    let bfb = round_half_away_from_zero(raw).clamp(0, 4095 as i32) as u16;
    self.dac1.set(Value::Bit12Right(bfb));
  }
}

fn round_half_away_from_zero(x: f32) -> i32 {
  let r = if x >= 0.0 { x + 0.5 } else { x - 0.5 };
  r as i32 // насыщающее приведение, NaN -> 0
}