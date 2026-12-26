//! A single wait for input and memory pressure, with no background timer.

use std::mem::size_of_val;

pub(super) fn private_bytes() -> Option<usize> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of_val(&counters) as u32;
    // SAFETY: the extended structure starts with PROCESS_MEMORY_COUNTERS.
    unsafe {
        GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), size).ok()?;
    }
    Some(counters.PrivateUsage)
}
use windows::core::Owned;
use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Memory::{
    CreateMemoryResourceNotification, HighMemoryResourceNotification, LowMemoryResourceNotification,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, ProcessMemoryPriority, ProcessPowerThrottling, SetProcessInformation,
    INFINITE, MEMORY_PRIORITY_BELOW_NORMAL, MEMORY_PRIORITY_INFORMATION, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG,
    MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, WM_QUIT,
};

/// Never replace a setting we cannot read back. Some Windows versions know
/// about memory priority but not the power throttling information class.
#[derive(Default)]
struct IdlePolicy {
    memory: Option<MEMORY_PRIORITY_INFORMATION>,
    power: Option<PROCESS_POWER_THROTTLING_STATE>,
}

impl IdlePolicy {
    fn enter() -> Self {
        let mut saved = Self::default();
        let mut memory = MEMORY_PRIORITY_INFORMATION::default();
        let mut power =
            PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        // SAFETY: the pseudo-handle is valid in this process. Each information
        // class receives its own structure and exact size for the duration of
        // the synchronous call.
        unsafe {
            let process = GetCurrentProcess();
            let len = size_of_val(&memory) as u32;
            if GetProcessInformation(process, ProcessMemoryPriority, (&raw mut memory).cast(), len).is_ok()
                && memory.MemoryPriority.0 > MEMORY_PRIORITY_BELOW_NORMAL.0
            {
                let lower = MEMORY_PRIORITY_INFORMATION { MemoryPriority: MEMORY_PRIORITY_BELOW_NORMAL };
                if SetProcessInformation(process, ProcessMemoryPriority, (&raw const lower).cast(), len).is_ok() {
                    saved.memory = Some(memory);
                }
            }
            let len = size_of_val(&power) as u32;
            if GetProcessInformation(process, ProcessPowerThrottling, (&raw mut power).cast(), len).is_ok() {
                let mut eco = power;
                eco.ControlMask |= PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
                eco.StateMask |= PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
                if eco != power
                    && SetProcessInformation(process, ProcessPowerThrottling, (&raw const eco).cast(), len).is_ok()
                {
                    saved.power = Some(power);
                }
            }
        }
        saved
    }
}

impl Drop for IdlePolicy {
    fn drop(&mut self) {
        // SAFETY: these are the original structures read by enter(), with
        // matching information classes and sizes.
        unsafe {
            let process = GetCurrentProcess();
            if let Some(power) = self.power {
                let _ = SetProcessInformation(
                    process,
                    ProcessPowerThrottling,
                    (&raw const power).cast(),
                    size_of_val(&power) as u32,
                );
            }
            if let Some(memory) = self.memory {
                let _ = SetProcessInformation(
                    process,
                    ProcessMemoryPriority,
                    (&raw const memory).cast(),
                    size_of_val(&memory) as u32,
                );
            }
        }
    }
}

fn notification(low: bool) -> Option<Owned<HANDLE>> {
    let kind = if low { LowMemoryResourceNotification } else { HighMemoryResourceNotification };
    // SAFETY: on success the fresh notification handle belongs to this loop.
    unsafe { CreateMemoryResourceNotification(kind).ok().map(|h| Owned::new(h)) }
}

pub(super) fn run_until(mut done: impl FnMut() -> bool, mut pressure: impl FnMut()) -> bool {
    let mut low = true;
    let mut event = notification(low);
    loop {
        if done() {
            return true;
        }
        let mut msg = MSG::default();
        // SAFETY: msg is a valid out-pointer. Check queued messages first so
        // a hotkey never has to wait for a memory cleanup.
        if !unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if let Some(handle) = event.as_deref() {
                let idle = IdlePolicy::enter();
                // SAFETY: event owns the handle throughout the wait.
                let result = unsafe {
                    MsgWaitForMultipleObjectsEx(
                        Some(std::slice::from_ref(handle)),
                        INFINITE,
                        QS_ALLINPUT,
                        MWMO_INPUTAVAILABLE,
                    )
                };
                drop(idle);
                if result == WAIT_OBJECT_0 {
                    if low {
                        pressure();
                        super::trim_working_set();
                    }
                    // This is a level-triggered signal. Wait for recovery
                    // before rearming it or persistent pressure spins the CPU.
                    low = !low;
                    event = notification(low);
                } else if result == WAIT_FAILED {
                    event = None;
                }
                continue;
            }
            // SAFETY: keep the ordinary message loop if notifications cannot
            // be created. GetMessageW writes a valid message on success.
            if unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 <= 0 {
                return false;
            }
        }
        if msg.message == WM_QUIT {
            return false;
        }
        // SAFETY: a successful PeekMessageW or GetMessageW filled msg.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
