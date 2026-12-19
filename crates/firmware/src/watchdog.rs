//! RTC watchdog: resets the frame when the firmware stops making progress.

use esp_hal::peripherals::RTC_TIMER;
use esp_hal::rtc_cntl::{Rtc, Rwdt, RwdtStage};
use esp_hal::time::Duration;

/// Longest the firmware may go without feeding the watchdog
const TIMEOUT: Duration = Duration::from_secs(300);

fn rwdt() -> Rwdt {
    // The watchdog registers are separate from the RTC timer its owner drives
    Rtc::new(unsafe { RTC_TIMER::steal() }).rwdt
}

/// Start the watchdog; from here `feed` must be called at least every `TIMEOUT`
pub fn start() {
    let mut rwdt = rwdt();
    rwdt.set_timeout(RwdtStage::Stage0, TIMEOUT);
    rwdt.enable();
    rwdt.feed();
}

/// Restart the countdown; called wherever the firmware makes progress
pub fn feed() {
    rwdt().feed();
}

/// Stop the watchdog, before a sleep it must not interrupt
pub fn stop() {
    rwdt().disable();
}
