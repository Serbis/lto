#![no_std]
#![no_main]

use ch32_hal::rcc::APBPrescaler;
use defmt_rtt as _;
use ch32_hal::adc::{Adc};
use ch32_hal::dac::{DacCh1};
use ch32_hal::i2c::{Config, ErrorInterruptHandler, EventInterruptHandler, I2c, SlaveConfig};
use ch32_hal::time::Hertz;
use defmt::{info};
use embassy_executor::Spawner;
use embassy_time::{Timer};
use ch32_hal::{bind_interrupts, peripherals};
use panic_halt as _;
use crate::circuit_peri::CiruitPeri;

pub mod state;
pub mod i2c_ctl;
pub mod circuit_peri;
pub mod regulator;

bind_interrupts!(struct Irqs {
  I2C1_EV => EventInterruptHandler<peripherals::I2C1>;
  I2C1_ER => ErrorInterruptHandler<peripherals::I2C1>;
});

#[defmt::panic_handler]
fn panic() -> ! {
    loop {}
}

#[embassy_executor::main(entry = "ch32_hal::entry")]
async fn main(spawner: Spawner) -> ! {
  let mut config = ch32_hal::Config::default();
  let mut rcc_config = ch32_hal::rcc::Config::SYSCLK_FREQ_144MHZ_HSE;
  rcc_config.apb1_pre = APBPrescaler::DIV4; 
  config.rcc = rcc_config;
  let p: ch32_hal::Peripherals = ch32_hal::init(config);
  
  Timer::after_millis(200).await;
  
  ch32_hal::debug::SDIPrint::enable();
  info!("System booted!");

  // Init I2C
  let slave = I2c::new_slave_with_dma::<0>(
    p.I2C1,
    p.PB6,
    p.PB7,
    Irqs,
    p.DMA1_CH6,
    p.DMA1_CH7,
    Hertz::khz(100),
    Config::default(),
    SlaveConfig::new(i2c_ctl::SLAVE_ADDR),
  )
  .unwrap();
  spawner.spawn(i2c_ctl::run(slave).unwrap());

  // Init adc
  let adc1 =  Adc::new(p.ADC1, Default::default());
  let adc2 = Adc::new(p.ADC2, Default::default());

  // Init dac
  let mut dac1 = DacCh1::new(p.DAC1, p.DMA2_CH3, p.PA4);
  dac1.enable();

  // Peri
  let mut ciruit_peri = CiruitPeri {
    adc1,
    adc2,
    dac1,
    adc_ch_pre_pin: p.PA1,
    adc_ch_diff_pin: p.PA2,
    adc_mptt_pin: p.PA3 
  };
  ciruit_peri.write_bfb_voltage(3.0);

  // Main loop
  regulator::regulator::regulate(ciruit_peri).await;

  loop {
    
  }
}



