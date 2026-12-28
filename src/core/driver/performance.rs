//! OEM profile registers for the Yaoshi 15 Air (0x1A) and Yilong 15 Pro (0x19).
//! Protocol evidence and implementation limits: PERFORMANCE.md and PROJECT-19.md.
use super::AcpiDriver;
use crate::core::error::{HalError, HalResult};
const REGISTERS: [u16; 8] = [0x751, 0x7ab, 0x783, 0x784, 0x785, 0x45b, 0x726, 0x727];

/// EC projects whose register layout has device evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Project {
    /// Yaoshi 15 Air / GM6IX9B: reads and writes validated.
    Yaoshi15Air,
    /// Yilong 15 Pro / GM5HG0A: reads and the profile field validated, see
    /// PROJECT-19.md. Full-fan and charge-limit writes are not available.
    Yilong15Pro,
}

impl Project {
    /// Low byte of the GPU fan tachometer. Project 0x19 keeps the active
    /// PL2 at 0x46B, so its tachometer pair is the contiguous 0x46C/0x46D.
    pub(crate) fn gpu_fan_low(self) -> u16 {
        match self {
            Project::Yaoshi15Air => 0x46b,
            Project::Yilong15Pro => 0x46d,
        }
    }

    /// Register and mask of the full-fan flag.
    pub(crate) fn fan_boost_bit(self) -> (u16, u8) {
        match self {
            Project::Yaoshi15Air => (0x751, 0x40),
            Project::Yilong15Pro => (0x768, 0x04),
        }
    }
}

/// Select a known telemetry layout and its matching profile protocol.
pub(crate) fn identify(project: u8) -> HalResult<Project> {
    match project {
        0x1a => Ok(Project::Yaoshi15Air),
        0x19 => Ok(Project::Yilong15Pro),
        _ => Err(HalError::unsupported(format!(
            "EC 项目 {project:#04x} 的寄存器布局尚未验证"
        ))),
    }
}

/// Gate for the project 0x1A write sequences.
pub(crate) fn require_project(project: u8) -> HalResult<()> {
    if project != 0x1a {
        return Err(HalError::unsupported(
            "当前 EC 控制仅适配已验证的耀世 15 Air / 0x1A",
        ));
    }
    Ok(())
}
pub fn read(driver: &AcpiDriver) -> HalResult<u8> {
    driver.transaction(|ec| {
        // The OEM custom profile sets 0x726 bit 7 and leaves the 0x751 mode
        // field at balanced; reporting balanced there would be wrong.
        if identify(ec.read(0x740)?)? == Project::Yilong15Pro && ec.read(0x726)? & 0x80 != 0 {
            return Err(HalError::unavailable("当前为 OEM 自定义档位，尚未解析"));
        }
        decode(ec.read(0x751)?)
    })
}

fn decode(register: u8) -> HalResult<u8> {
    // The physical mode key leaves bit 5 set in both balanced (0x20,
    // blue LED) and beast (0x30, purple LED). It is not a profile bit.
    // Ignore it and the independent full-fan flag. The existing software
    // office encoding 0xA0 still decodes through its bit 7.
    let value = register & 0x90;
    match value {
        0x80 => Ok(0),
        0 => Ok(1),
        0x10 => Ok(2),
        _ => Err(HalError::unavailable(format!(
            "当前 EC 档位 {value:#x} 尚未解析"
        ))),
    }
}

fn profile_field(mode: u8) -> HalResult<u8> {
    match mode {
        0 => Ok(0xa0),
        1 => Ok(0),
        2 => Ok(0x10),
        _ => Err(HalError::unsupported("OEM 自定义档位尚未实现")),
    }
}

// The GM5HG0A firmware derives CPU limits from the profile field. Dynamic
// Boost has separate limits and control bits, which must precede the profile.
const YILONG_REGISTERS: [u16; 4] = [0x746, 0x745, 0x743, 0x751];

fn yilong_profile(field: u8, before: [u8; 4]) -> [u8; 4] {
    let boost = field == 0x10;
    [
        if boost { 0x19 } else { 0 },
        if boost { 0xff } else { 0 },
        (before[2] & !0x06) | if boost { 0x06 } else { 0 },
        (before[3] & !0xb0) | field,
    ]
}

pub fn apply(driver: &AcpiDriver, mode: u8) -> HalResult<()> {
    let value = profile_field(mode)?;
    driver.transaction(|ec| {
        let project = ec.read(0x740)?;
        if identify(project)? == Project::Yilong15Pro {
            if ec.read(0x726)? & 0x80 != 0 {
                return Err(HalError::unavailable(
                    "OEM 自定义档位生效中，退出路径尚未在此机型验证",
                ));
            }
            let mut before = [0u8; 4];
            for (i, address) in YILONG_REGISTERS.iter().enumerate() {
                before[i] = ec.read(*address)?;
            }
            let values = yilong_profile(value, before);
            let result = YILONG_REGISTERS
                .iter()
                .zip(values)
                .try_for_each(|(address, value)| ec.write_verified(*address, value));
            let snapshot: Vec<_> = YILONG_REGISTERS.into_iter().zip(before).collect();
            return super::rollback::recover(result, &snapshot, |address, value| {
                ec.write_verified(address, value)
            });
        }
        require_project(project)?;
        let mut before = [0u8; 8];
        for (i, address) in REGISTERS.iter().enumerate() {
            before[i] = ec.read(*address)?;
        }
        let trigger = ec.read(0x767)?;
        let base = if mode == 0 { 0x734 } else { 0x730 };
        let limits = [ec.read(base)?, ec.read(base + 1)?, ec.read(base + 2)?];
        if limits.iter().any(|v| *v == 0 || *v > 250) {
            return Err(HalError::unavailable("固件没有提供有效的默认功耗限制"));
        }
        let result = (|| {
            // Exit auxiliary profile overrides before choosing the OEM fan table.
            ec.write_verified(0x726, before[6] & !0x80)?;
            ec.write_verified(0x727, before[7] & !0x40)?;
            for (i, value) in limits.iter().enumerate() {
                ec.write_verified(0x783 + i as u16, *value)?;
            }
            ec.write_verified(
                0x7ab,
                (before[1] & !0x1e) | if mode == 2 { 0x10 } else { 0 },
            )?;
            ec.write_verified(0x45b, u8::from(mode == 0))?;
            ec.write_verified(0x751, (before[0] & !0xb0) | value)?;
            ec.write_command(
                0x767,
                (trigger & !0x08) | 0x20 | if mode == 0 { 8 } else { 0 },
            )
        })();
        let mut snapshot: Vec<_> = REGISTERS.into_iter().zip(before).collect();
        snapshot.push((0x767, trigger | 0x20));
        super::rollback::recover(result, &snapshot, |address, value| {
            if address == 0x767 {
                ec.write_command(address, value)
            } else {
                ec.write_verified(address, value)
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{
        decode, identify, profile_field, require_project, yilong_profile, Project, YILONG_REGISTERS,
    };

    #[test]
    fn yilong_profiles_match_oem_boost_and_preserve_unrelated_bits() {
        assert_eq!(YILONG_REGISTERS, [0x746, 0x745, 0x743, 0x751]);
        let balanced = [0, 0, 0x81, 0x45];
        let turbo = yilong_profile(profile_field(2).unwrap(), balanced);
        assert_eq!(turbo, [25, 255, 0x87, 0x55]);
        assert_eq!(yilong_profile(profile_field(1).unwrap(), turbo), balanced);
        let office = yilong_profile(profile_field(0).unwrap(), turbo);
        assert_eq!(office, [0, 0, 0x81, 0xe5]);
        assert_eq!(decode(office[3]).unwrap(), 0);
        assert!(profile_field(3).is_err());
    }

    #[test]
    fn known_projects_have_distinct_fan_layouts() {
        for project in 0..=255u8 {
            assert_eq!(
                identify(project).is_ok(),
                matches!(project, 0x19 | 0x1a),
                "project {project:#x}"
            );
        }
        assert!(require_project(0x19).is_err());
        assert_eq!(Project::Yaoshi15Air.gpu_fan_low(), 0x46b);
        assert_eq!(Project::Yilong15Pro.gpu_fan_low(), 0x46d);
        assert_eq!(Project::Yaoshi15Air.fan_boost_bit(), (0x751, 0x40));
        assert_eq!(Project::Yilong15Pro.fan_boost_bit(), (0x768, 0x04));
    }

    #[test]
    fn ec_controls_require_the_validated_project() {
        for project in 0..=255 {
            assert_eq!(require_project(project).is_ok(), project == 0x1a);
        }
    }

    #[test]
    fn physical_key_profiles_ignore_bit_five_and_full_fan_state() {
        for (raw, expected) in [
            (0, 1),
            (0x20, 1),
            (0x10, 2),
            (0x30, 2),
            (0x80, 0),
            (0xa0, 0),
        ] {
            assert_eq!(decode(raw).unwrap(), expected);
            assert_eq!(decode(raw | 0x40).unwrap(), expected);
        }
        assert!(decode(0x90).is_err());
        assert!(decode(0xb0).is_err());
    }
}
