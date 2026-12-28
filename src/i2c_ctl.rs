use ch32_hal::{i2c::{I2c, SlaveCommandKind}, peripherals};
use defmt::{info, warn};
use crate::state;

pub const SLAVE_ADDR: u8 = 0x42;

#[repr(u8)]
enum Reg {
  Status = 0x00,

  InVoltage = 0x01,
  OutVoltage = 0x02,
  OutCurrent = 0x03,
  Mode = 0x04,
  MpttTarget = 0x05,
  OutVoltageTarget = 0x06,
  OutCurrentTarget = 0x07,

  LiChargeMode = 0x08,

  WhoAmI = 0x0F,
}

impl Reg {
  fn from_addr(addr: u8) -> Option<Self> {
    match addr {
      0x00 => Some(Self::Status),
      0x01 => Some(Self::InVoltage),
      0x02 => Some(Self::OutVoltage),
      0x03 => Some(Self::OutCurrent),
      0x04 => Some(Self::Mode),
      0x05 => Some(Self::MpttTarget),
      0x06 => Some(Self::OutVoltageTarget),
      0x07 => Some(Self::OutCurrentTarget),
      0x08 => Some(Self::LiChargeMode),
      0x0F => Some(Self::WhoAmI),
      _ => None,
    }
  }
}


#[embassy_executor::task]
pub async fn run(mut i2c: I2c<'static, peripherals::I2C1, ch32_hal::mode::Async, ch32_hal::i2c::mode::Slave>) {
  info!("I2C slave 0x{:02X} listening on PB8/PB9", SLAVE_ADDR);

  let mut reg_ptr: u8 = 0;

  loop {
    let command = match i2c.listen().await {
      Ok(command) => command,
      Err(e) => {
        warn!("listen error: {:?}", e);
        continue;
      }
    };

    match command.kind {
      SlaveCommandKind::Write | SlaveCommandKind::GeneralCall => {
        let mut buf = [0u8; 16];
        let len = match i2c.respond_to_write(&mut buf).await {
          Ok(len) => len,
          Err(e) => {
            warn!("write error: {:?}", e);
            continue;
          }
        };

        if len >= 1 {
          reg_ptr = buf[0];
          
          // При len == 1 просто устанавливается reg_ptr (перед операцией Read).
          // При len >= 2 выполняется одиночная или burst-запись с автоинкрементом адреса.
          if len >= 2 {
            match Reg::from_addr(reg_ptr) {
              Some(Reg::Mode) => {
                let mode = match buf[1] {
                  0x00 => state::Mode::Cc,
                  0x01 => state::Mode::Cv,
                  0x02 => state::Mode::LiIon1S,
                  _ => state::Mode::Fail
                };
                state::CONFIG.lock(|c| {
                  let mut cfg = c.borrow_mut();
                  cfg.mode = mode;
                  cfg.target_current = 0.0;
                  cfg.target_voltage = 1.0;
                });
              },
              Some(Reg::MpttTarget) => {
                state::CONFIG.lock(|c| {
                  let mut cfg = c.borrow_mut();
                  if len >= 5 {
                    cfg.mptt_min = f32::from_le_bytes(buf[1..5].try_into().unwrap())
                  }
                });
              },
              Some(Reg::OutVoltageTarget) => {
                state::CONFIG.lock(|c| {
                  let mut cfg = c.borrow_mut();
                  if len >= 5 {
                    cfg.target_voltage = f32::from_le_bytes(buf[1..5].try_into().unwrap())
                  }
                });
              },
              Some(Reg::OutCurrentTarget) => {
                state::CONFIG.lock(|c| {
                  let mut cfg = c.borrow_mut();
                  if len >= 5 {
                    cfg.target_current = f32::from_le_bytes(buf[1..5].try_into().unwrap())
                  }
                });
              },
                Some(_) => todo!(),
                None => todo!(),
            }
          }
        }
      }

      SlaveCommandKind::Read => {
        let buff: [u8; 4] = match Reg::from_addr(reg_ptr) {
          Some(Reg::Status) => {
            [0x00, 0x00, 0x00, 0x00]
          },
          Some(Reg::InVoltage) => {
            let t = state::TELEMETRY.lock(|t| *t.borrow());
            t.mptt_voltage.to_le_bytes()
          },
          Some(Reg::OutVoltage) => {
            let t = state::TELEMETRY.lock(|t| *t.borrow());
            t.out_voltage.to_le_bytes()
          },
          Some(Reg::OutCurrent) => {
            let t = state::TELEMETRY.lock(|t| *t.borrow());
            t.ch_current.to_le_bytes()
          },
          Some(Reg::Mode) => {
            let c = state::CONFIG.lock(|c| *c.borrow());
            match c.mode {
                state::Mode::Cc => [0x00, 0x00, 0x00, 0x00],
                state::Mode::Cv => [0x01, 0x00, 0x00, 0x00],
                state::Mode::LiIon1S => [0x02, 0x00, 0x00, 0x00],
                state::Mode::Fail => [0xFF, 0x00, 0x00, 0x00],
            }
          },
          Some(Reg::MpttTarget) => {
            let c = state::CONFIG.lock(|c| *c.borrow());
            c.mptt_min.to_le_bytes()
          },
          Some(Reg::OutVoltageTarget) => {
            let c = state::CONFIG.lock(|c| *c.borrow());
            c.target_voltage.to_le_bytes()
          },
          Some(Reg::OutCurrentTarget) => {
            let c = state::CONFIG.lock(|c| *c.borrow());
            c.target_current.to_le_bytes()
          },
          Some(Reg::WhoAmI) => {
            [0x42, 0x00, 0x00, 0x00]
          },
          Some(Reg::LiChargeMode) => {
            let t = state::TELEMETRY.lock(|t| *t.borrow());
            [t.li_charge_mode as u8, 0x00, 0x00, 0x00]
          },
          None => {
            [0x00, 0x00, 0x00, 0x00]
          },
        };

        let _status = match i2c.respond_to_read(&buff).await {
          Ok(status) => status,
          Err(e) => {
            warn!("read error: {:?}", e);
            continue;
          }
        };
      }
    }
  }
}