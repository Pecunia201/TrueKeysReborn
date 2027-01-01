//! `wevtapi.dll` or `avrt.dll` beside `cnf.exe`: loads `mods\native_input.dll` under CNF, which has no mods folder.
//!
//! CNF starts with Windows' files of both names, so this one is loaded in place of either when it lies beside the
//! program. It has the functions of both, and every call goes on to Windows' own. The download has it as `wevtapi.dll`
//! (`avrt.dll` up to 2.0.11), as other mods for CNF are an `avrt.dll` too. What happens, in order:
//! 1. [`DllMain`]: CNF's `VirtualProtect` import is ours, which only looks whether the title is mapped yet.
//! 2. CNF maps the title at its own address, and makes its code runnable: a jump goes on the title's entry point.
//! 3. CNF has set everything up and starts the title: at the jump the entry point is put back, the mod is loaded (it
//!    finds the title by itself), and the title starts.
//!
//! All in memory: no file of CNF or of the title is changed. The way in is that of `cnf-truekeys` by nevardasilva
//! (GPL-3.0); the code is our own.

#![cfg(windows)]
#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{ERROR_PROC_NOT_FOUND, GetLastError, SetLastError};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS, PAGE_READWRITE, VirtualProtect, VirtualQuery};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Where the title asks to be, and CNF maps it.
const TITLE: usize = 0x1_4000_0000;
/// The title's build 1.0.2.1, the one the mod knows: its link time, size and entry point.
const TIMESTAMP: u32 = 0x6af7_83d4;
const SIZE: usize = 0xb06_d000;
const ENTRY: usize = 0x56a_1ec8;
/// `jmp [rip]` and the address.
const JUMP: usize = 14;

// Windows' own functions.

static AVRT: Own = Own("avrt.dll", OnceLock::new());
static WEVTAPI: Own = Own("wevtapi.dll", OnceLock::new());

/// A file in Windows' own folder, loaded when first asked for.
struct Own(&'static str, OnceLock<usize>);

impl Own {
    fn function(&self, name: &std::ffi::CStr) -> usize {
        let module = *self.1.get_or_init(|| {
            let mut path = vec![0u16; 512];
            // SAFETY: room for that many characters; the path is zero-terminated below.
            unsafe {
                let n = GetSystemDirectoryW(path.as_mut_ptr(), 400) as usize;
                if n == 0 || n >= 400 {
                    return 0;
                }
                path.truncate(n);
                path.push(u16::from(b'\\'));
                path.extend(self.0.encode_utf16().chain(Some(0)));
                LoadLibraryW(path.as_ptr()) as usize
            }
        });
        if module == 0 {
            return 0;
        }
        // SAFETY: a loaded module and a zero-terminated name.
        unsafe { GetProcAddress(module as _, name.as_ptr().cast()) }.map_or(0, |f| f as usize)
    }
}

/// Every function of both files takes at most ten whole numbers or pointers. One that takes fewer leaves the rest alone.
type Any = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize;

macro_rules! pass_on {
    ($own:ident: $($name:ident)*) => { $(
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $name(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize, i: usize, j: usize) -> usize {
            static TO: AtomicUsize = AtomicUsize::new(0);
            let mut to = TO.load(Ordering::Relaxed);
            if to == 0 {
                to = $own.function(const { match std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()) { Ok(name) => name, Err(_) => panic!() } });
                TO.store(to, Ordering::Relaxed);
            }
            if to == 0 {
                // SAFETY: sets this thread's last error.
                unsafe { SetLastError(ERROR_PROC_NOT_FOUND) };
                return 0;
            }
            // SAFETY: Windows' own function with the caller's arguments.
            unsafe { std::mem::transmute::<usize, Any>(to)(a, b, c, d, e, f, g, h, i, j) }
        }
    )* };
}
pass_on! { AVRT:
    AvCreateTaskIndex AvQuerySystemResponsiveness AvQueryTaskIndexValue AvRevertMmThreadCharacteristics
    AvRtCreateThreadOrderingGroup AvRtCreateThreadOrderingGroupExA AvRtCreateThreadOrderingGroupExW
    AvRtDeleteThreadOrderingGroup AvRtJoinThreadOrderingGroup AvRtLeaveThreadOrderingGroup AvRtWaitOnThreadOrderingGroup
    AvSetMmMaxThreadCharacteristicsA AvSetMmMaxThreadCharacteristicsW AvSetMmThreadCharacteristicsA
    AvSetMmThreadCharacteristicsW AvSetMmThreadPriority AvSetMultimediaMode AvTaskIndexYield AvTaskIndexYieldCancel
    AvThreadOpenTaskIndex
}
pass_on! { WEVTAPI:
    EvtArchiveExportedLog EvtCancel EvtClearLog EvtClose EvtCreateBookmark EvtCreateRenderContext EvtExportLog
    EvtFormatMessage EvtGetChannelConfigProperty EvtGetEventInfo EvtGetEventMetadataProperty EvtGetExtendedStatus
    EvtGetLogInfo EvtGetObjectArrayProperty EvtGetObjectArraySize EvtGetPublisherMetadataProperty EvtGetQueryInfo
    EvtIntAssertConfig EvtIntCreateBinXMLFromCustomXML EvtIntCreateLocalLogfile EvtIntGetClassicLogDisplayName
    EvtIntRenderResourceEventTemplate EvtIntReportAuthzEventAndSourceAsync EvtIntReportEventAndSourceAsync
    EvtIntRetractConfig EvtIntSysprepCleanup EvtIntWriteXmlEventToLocalLogfile EvtNext EvtNextChannelPath
    EvtNextEventMetadata EvtNextPublisherId EvtOpenChannelConfig EvtOpenChannelEnum EvtOpenEventMetadataEnum EvtOpenLog
    EvtOpenPublisherEnum EvtOpenPublisherMetadata EvtOpenSession EvtQuery EvtRender EvtSaveChannelConfig EvtSeek
    EvtSetChannelConfigProperty EvtSubscribe EvtUpdateBookmark
}

// The log: `EasyKeys-cnf.log` beside this file.

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

fn say(text: &str) {
    static FILE: OnceLock<Option<std::sync::Mutex<std::fs::File>>> = OnceLock::new();
    let file = FILE.get_or_init(|| Some(std::sync::Mutex::new(std::fs::File::create(FOLDER.get()?.join("EasyKeys-cnf.log")).ok()?)));
    if let Some(mut file) = file.as_ref().and_then(|f| f.lock().ok()) {
        let _ = write!(file, "{text}\r\n");
    }
}

/// Whether `len` bytes at `at` can be read, and whether they can run.
fn readable(at: usize, len: usize) -> Option<bool> {
    // SAFETY: a plain query of our own memory.
    unsafe {
        let mut about: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        if VirtualQuery(at as *const c_void, &mut about, size_of::<MEMORY_BASIC_INFORMATION>()) == 0 || about.State != MEM_COMMIT || about.Protect & (PAGE_NOACCESS | PAGE_GUARD) != 0 {
            return None;
        }
        (at + len <= about.BaseAddress as usize + about.RegionSize).then_some(about.Protect & 0xf0 != 0)
    }
}

/// Writes code; no thread may run there.
unsafe fn write_code(at: usize, bytes: &[u8; JUMP]) -> bool {
    let mut was = 0;
    // SAFETY: the caller's place, made writable for the write alone.
    unsafe {
        if VirtualProtect(at as *const c_void, JUMP, PAGE_EXECUTE_READWRITE, &mut was) == 0 {
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, JUMP);
        VirtualProtect(at as *const c_void, JUMP, was, &mut was);
        FlushInstructionCache(GetCurrentProcess(), at as *const c_void, JUMP);
    }
    true
}

static OWN_CODE: OnceLock<[u8; JUMP]> = OnceLock::new();
static ENTRY_AT: AtomicUsize = AtomicUsize::new(TITLE + ENTRY);

/// The title is mapped and can run: the jump goes on its entry point, once.
fn look() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Acquire) || readable(TITLE, 0x400).is_none() || readable(TITLE + ENTRY, JUMP) != Some(true) {
        return;
    }
    // SAFETY: both places were just found readable.
    let code = unsafe {
        let u32_at = |at: usize| (at as *const u32).read_unaligned();
        let nt = TITLE + u32_at(TITLE + 0x3c) as usize;
        if (TITLE as *const u16).read() != 0x5a4d || nt > TITLE + 0x300 || u32_at(nt) != 0x4550 {
            return;
        }
        if u32_at(nt + 8) != TIMESTAMP {
            if !DONE.swap(true, Ordering::AcqRel) {
                say("This is not build 1.0.2.1 of the game: the mod stays off.");
            }
            return;
        }
        ((TITLE + ENTRY) as *const [u8; JUMP]).read()
    };
    // Mapped, but not filled yet.
    if code.iter().all(|&b| b == 0) || DONE.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = OWN_CODE.set(code);
    let mut jump = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    jump[6..].copy_from_slice(&(at_entry as *const () as usize).to_le_bytes());
    // SAFETY: the title does not run yet.
    let placed = unsafe { write_code(TITLE + ENTRY, &jump) };
    say(if placed { "The game is mapped; waiting for it to start." } else { "The game is mapped, but its entry point can't be written: the mod stays off." });
}

/// The entry point, reached by CNF's thread that starts the title: keeps what it was called with.
#[unsafe(naked)]
unsafe extern "system" fn at_entry() {
    std::arch::naked_asm!(
        "push rbp",
        "mov rbp, rsp",
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "sub rsp, 0x40",
        "and rsp, -16",
        "call {load}",
        "lea rsp, [rbp - 0x20]",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "pop rbp",
        "jmp qword ptr [rip + {entry}]",
        load = sym load,
        entry = sym ENTRY_AT,
    )
}

extern "system" fn load() {
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the only thread there is at the entry point, and it is here.
        if let Some(code) = OWN_CODE.get()
            && !unsafe { write_code(TITLE + ENTRY, code) }
        {
            say("The game's entry point could not be put back.");
        }
        let Some(folder) = FOLDER.get() else { return };
        let file = folder.join("mods").join("native_input.dll");
        if !file.is_file() {
            say("mods\\native_input.dll is not there: put the mods folder beside cnf.exe.");
            return;
        }
        let wide: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: a zero-terminated path; not under the loader's lock.
        unsafe {
            if LoadLibraryW(wide.as_ptr()).is_null() {
                say(&format!("mods\\native_input.dll can't be loaded: error {}.", GetLastError()));
            } else {
                say("EasyKeys is loaded.");
            }
        }
    });
}

type Protect = unsafe extern "system" fn(*const c_void, usize, u32, *mut u32) -> i32;
static PROTECT: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn protect(at: *const c_void, len: usize, to: u32, was: *mut u32) -> i32 {
    // SAFETY: CNF's own call, to the function its import had.
    let done = unsafe { std::mem::transmute::<usize, Protect>(PROTECT.load(Ordering::Acquire))(at, len, to, was) };
    if done != 0 && (at as usize) < TITLE + SIZE && at as usize + len > TITLE {
        // SAFETY: the thread's last error is kept for CNF.
        unsafe {
            let error = GetLastError();
            look();
            SetLastError(error);
        }
    }
    done
}

/// Puts [`protect`] in the program's import of `VirtualProtect`.
unsafe fn take_import() -> bool {
    // SAFETY: the program's own headers and imports, bound before this file's start.
    unsafe {
        let program = GetModuleHandleW(std::ptr::null()) as usize;
        let u32_at = |at: usize| (at as *const u32).read_unaligned() as usize;
        let nt = program + u32_at(program + 0x3c);
        let mut table = program + u32_at(nt + 24 + 112 + 8);
        while table != program && u32_at(table + 12) != 0 {
            let (names, slots) = (u32_at(table), u32_at(table + 16));
            table += 20;
            if names == 0 {
                continue;
            }
            for n in 0.. {
                let name = ((program + names + n * 8) as *const u64).read_unaligned();
                if name == 0 {
                    break;
                }
                if name >> 63 != 0 || std::ffi::CStr::from_ptr((program + name as usize + 2) as *const i8) != c"VirtualProtect" {
                    continue;
                }
                let slot = (program + slots + n * 8) as *mut usize;
                let mut was = 0;
                if VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut was) == 0 {
                    return false;
                }
                PROTECT.store(slot.read(), Ordering::Release);
                slot.write(protect as *const () as usize);
                VirtualProtect(slot.cast(), 8, was, &mut was);
                return true;
            }
        }
    }
    false
}

fn file_of(module: *mut c_void) -> Option<PathBuf> {
    let mut name = vec![0u16; 32768];
    // SAFETY: a module of this process and room for that many characters.
    let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    (n != 0 && n < name.len()).then(|| std::ffi::OsString::from_wide(&name[..n]).into())
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module.
        unsafe { DisableThreadLibraryCalls(module) };
        let _ = std::panic::catch_unwind(|| {
            let off = std::env::var("NATIVE_INPUT").is_ok_and(|v| matches!(v.trim(), "0" | "off"));
            let cnf = file_of(std::ptr::null_mut()).is_some_and(|f| f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("cnf.exe")));
            let Some(folder) = file_of(module).and_then(|f| Some(f.parent()?.to_owned())).filter(|_| cnf && !off) else { return };
            let _ = FOLDER.set(folder);
            say(concat!("EasyKeys' starter for CNF, ", env!("CARGO_PKG_VERSION")));
            // SAFETY: under the loader's lock, before the program's own code.
            if !unsafe { take_import() } {
                say("CNF's VirtualProtect was not found: the mod stays off. This may be a newer CNF.");
            }
        });
    }
    1
}
