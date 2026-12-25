#[cfg_attr(unix, path = "cpu/unix.rs")]
#[cfg_attr(windows, path = "cpu/windows.rs")]
mod sys;

use crate::prelude::*;
use std::env::consts::ARCH;

pub fn check_cpu() -> Result<(), Message> {
    let processor = sys::processor();
    if processor != ARCH {
        return Err(Message::CpuMismatch(processor));
    }
    Ok(())
}
