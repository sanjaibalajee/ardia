use std::{mem::size_of, thread::JoinHandle};

use gpui_util::ResultExt;
use windows::{
    Win32::{
        Foundation::HMODULE,
        System::{
            LibraryLoader::{
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW,
                LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
            },
            Memory::{PrefetchVirtualMemory, WIN32_MEMORY_RANGE_ENTRY},
            ProcessStatus::{K32GetModuleInformation, MODULEINFO},
            Threading::GetCurrentProcess,
        },
    },
    core::{PCWSTR, Result, w},
};

const FIRST_WINDOW_LIBRARIES: [PCWSTR; 8] = [
    w!("TextShaping.dll"),
    w!("UIAutomationCore.dll"),
    w!("CoreMessaging.dll"),
    w!("CoreUIComponents.dll"),
    w!("twinapi.appcore.dll"),
    w!("DirectManipulation.dll"),
    w!("DataExchange.dll"),
    w!("sxs.dll"),
];

pub(crate) struct FirstUse(Option<JoinHandle<()>>);

impl FirstUse {
    pub(crate) fn start() -> Self {
        let worker = std::thread::Builder::new()
            .name("FirstUse".to_owned())
            .spawn(|| {
                if !gpui::h4::off("image") {
                    own_module().and_then(read_ahead).log_err();
                }
                if gpui::h4::off("libs") {
                    return;
                }
                for library in FIRST_WINDOW_LIBRARIES {
                    unsafe { LoadLibraryExW(library, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                        .and_then(read_ahead)
                        .log_err();
                }
            })
            .log_err();
        Self(worker)
    }
}

impl Drop for FirstUse {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take()
            && worker.join().is_err()
        {
            log::error!("the thread that loads the first window's libraries panicked");
        }
    }
}

fn own_module() -> Result<HMODULE> {
    let mut module = HMODULE::default();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(own_module as *const u16),
            &mut module,
        )?;
    }
    Ok(module)
}

fn read_ahead(module: HMODULE) -> Result<()> {
    let mut image = MODULEINFO::default();
    unsafe {
        K32GetModuleInformation(
            GetCurrentProcess(),
            module,
            &mut image,
            size_of::<MODULEINFO>() as u32,
        )
        .ok()?;
        PrefetchVirtualMemory(
            GetCurrentProcess(),
            &[WIN32_MEMORY_RANGE_ENTRY {
                VirtualAddress: image.lpBaseOfDll,
                NumberOfBytes: image.SizeOfImage as usize,
            }],
            0,
        )
    }
}
