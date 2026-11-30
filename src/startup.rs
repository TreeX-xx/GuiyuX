// 登录启动项见 .agents/notes/module.md「设置窗口与常驻核心」。
use std::{
    env, io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
        RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
    },
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
// Task Manager stores the enabled/disabled state separately from the Run entry.
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "GuiyuX";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn same_exe(saved: &[u16], exe: &Path) -> bool {
    let saved = saved
        .strip_prefix(&[b'"' as u16])
        .and_then(|s| s.strip_suffix(&[b'"' as u16]))
        .unwrap_or(saved);
    let expected: Vec<u16> = exe.as_os_str().encode_wide().collect();
    saved.len() == expected.len()
        && saved.iter().zip(&expected).all(|(&a, &b)| {
            let lower = |c: u16| {
                if (b'A' as u16..=b'Z' as u16).contains(&c) {
                    c | 0x20
                } else {
                    c
                }
            };
            lower(a) == lower(b)
        })
}

fn approved_flag(flag: Option<u8>) -> bool {
    matches!(flag, None | Some(2) | Some(6))
}

fn approved() -> bool {
    let mut data = [0u8; 16];
    let mut size = data.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(APPROVED_KEY).as_ptr(),
            wide(VALUE).as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        // A missing marker leaves the Run entry enabled.
        return approved_flag(None);
    }
    approved_flag((size > 0).then(|| data[0]))
}

fn command() -> io::Result<Option<Vec<u16>>> {
    let key = wide(RUN_KEY);
    let name = wide(VALUE);
    let mut bytes = 0u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        )
    };
    if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(None);
    }
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let mut data = vec![0u16; (bytes as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    data.truncate(bytes as usize / 2);
    if let Some(end) = data.iter().position(|&c| c == 0) {
        data.truncate(end);
    }
    Ok(Some(data))
}

pub fn enabled() -> bool {
    let Ok(exe) = env::current_exe() else {
        return false;
    };
    command()
        .ok()
        .flatten()
        .is_some_and(|saved| same_exe(&saved, &exe))
        && approved()
}

fn remove(key_path: &str) -> io::Result<()> {
    let mut key: HKEY = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(key_path).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(());
    }
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let status = unsafe { RegDeleteValueW(key, wide(VALUE).as_ptr()) };
    unsafe { RegCloseKey(key) };
    if matches!(status, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

fn write(data: &[u16]) -> io::Result<()> {
    // RegSetKeyValue creates the Run key if the profile does not have it yet.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(VALUE).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * size_of::<u16>()) as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

pub fn set(enabled: bool) -> io::Result<()> {
    if enabled {
        // Read the path only when registering, so the saved command is always current.
        let mut data = vec![b'"' as u16];
        data.extend(env::current_exe()?.as_os_str().encode_wide());
        data.push(b'"' as u16);
        data.push(0);
        write(&data)?;
        // A Task Manager disable must not keep the newly enabled entry off.
        remove(APPROVED_KEY)?;
    } else {
        remove(RUN_KEY)?;
        remove(APPROVED_KEY)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_command_matches_the_same_executable_in_any_ascii_case() {
        let exe = Path::new(r"C:\Program Files\GuiyuX\guiyux.exe");
        let saved = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert!(same_exe(
            &saved("\"c:\\program files\\guiyux\\GUIYUX.EXE\""),
            exe
        ));
        assert!(same_exe(
            &saved("C:\\Program Files\\GuiyuX\\guiyux.exe"),
            exe
        ));
        assert!(!same_exe(&saved("\"C:\\Other\\guiyux.exe\""), exe));
        assert!(!same_exe(&saved("C:\\Program Files\\GuiyuX"), exe));
    }

    #[test]
    fn task_manager_disabled_markers_keep_startup_off() {
        assert!(approved_flag(None));
        assert!(approved_flag(Some(2)));
        assert!(approved_flag(Some(6)));
        assert!(!approved_flag(Some(3)));
        assert!(!approved_flag(Some(0)));
    }
}
