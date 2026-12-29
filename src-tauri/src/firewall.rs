//! Windows lets nobody in unless a rule says so, and a phone is somebody. The
//! installer adds the rule; here it is checked, and put back when it is gone.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Firewall {
    Open,
    /// No rule about the program at all.
    Missing,
    /// A rule against it: somebody pressed "Cancel" when Windows asked.
    Blocked,
    Unknown,
}

/// The program is started with this by itself, as administrator.
pub const ALLOW: &str = "--allow-phones";

/// Goes through the rules as Windows keeps them:
/// "v2.31|Action=Allow|Active=TRUE|Dir=In|App=C:\Program Files\…\dropper.exe|Name=…|"
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn judge(rules: impl IntoIterator<Item = String>, program: &str, expand: impl Fn(&str) -> String) -> Firewall {
    let program = program.to_lowercase();
    let mut verdict = Firewall::Missing;
    for rule in rules {
        let field = |name: &str| {
            rule.split('|').find_map(|part| part.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v))
        };
        let ours = field("App").is_some_and(|app| expand(app).to_lowercase() == program);
        let active = field("Active").is_none_or(|v| v.eq_ignore_ascii_case("true"));
        if !ours || !active || !field("Dir").is_some_and(|v| v.eq_ignore_ascii_case("in")) {
            continue;
        }
        if field("Action").is_some_and(|v| v.eq_ignore_ascii_case("block")) {
            return Firewall::Blocked; // stronger than any permission
        }
        verdict = Firewall::Open;
    }
    verdict
}

#[cfg(windows)]
mod imp {
    use super::{judge, Firewall, ALLOW};
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    const POLICY: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
    const NO_WINDOW: u32 = 0x0800_0000;

    fn program() -> std::io::Result<String> {
        Ok(std::env::current_exe()?.to_string_lossy().trim_start_matches(r"\\?\").to_owned())
    }

    /// "%ProgramFiles%\…" is how the Windows settings write it.
    fn expand(path: &str) -> String {
        let mut out = path.to_owned();
        for name in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)", "SystemDrive", "SystemRoot", "LOCALAPPDATA", "USERPROFILE"] {
            let mark = format!("%{name}%").to_lowercase();
            if let (Some(at), Ok(value)) = (out.to_lowercase().find(&mark), std::env::var(name)) {
                out.replace_range(at..at + mark.len(), &value);
            }
        }
        out
    }

    pub fn check() -> Firewall {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        let Ok(policy) = machine.open_subkey(POLICY) else { return Firewall::Unknown };
        let on = |profile: &str| {
            policy.open_subkey(profile).and_then(|k| k.get_value::<u32, _>("EnableFirewall")).is_ok_and(|v| v != 0)
        };
        if !["StandardProfile", "PublicProfile", "DomainProfile"].into_iter().any(on) {
            return Firewall::Open; // switched off
        }
        let (Ok(rules), Ok(program)) = (policy.open_subkey("FirewallRules"), program()) else { return Firewall::Unknown };
        let texts: Vec<String> = rules.enum_values().flatten().map(|(name, _)| rules.get_value(name).unwrap_or_default()).collect();
        judge(texts, &program, expand)
    }

    /// Runs as administrator: replaces whatever is said about the program.
    pub fn allow_here() -> i32 {
        let Ok(program) = program() else { return 2 };
        let netsh = |command: String| {
            Command::new("netsh")
                .raw_arg(format!("advfirewall firewall {command} dir=in program=\"{program}\""))
                .creation_flags(NO_WINDOW)
                .status()
                .is_ok_and(|s| s.success())
        };
        netsh("delete rule name=all".into()); // fails when there is nothing to delete
        let added = netsh("add rule name=\"DROPPER\" action=allow enable=yes profile=any remoteip=localsubnet".into());
        i32::from(!added)
    }

    /// Starts another copy of the program as administrator and waits for it.
    /// False when the person said no.
    pub fn ask() -> std::io::Result<bool> {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
        use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
        use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

        let (file, arguments) = (HSTRING::from(program()?), HSTRING::from(ALLOW));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(arguments.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        unsafe {
            if let Err(e) = ShellExecuteExW(&mut info) {
                return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(false) } else { Err(e.into()) };
            }
            if !info.hProcess.is_invalid() {
                WaitForSingleObject(info.hProcess, INFINITE);
                let _ = CloseHandle(info.hProcess);
            }
        }
        Ok(true)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Firewall;

    pub fn check() -> Firewall {
        Firewall::Open
    }
    pub fn allow_here() -> i32 {
        0
    }
    pub fn ask() -> std::io::Result<bool> {
        Ok(true)
    }
}

pub use imp::{allow_here, ask, check};

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Program Files\DROPPER\dropper.exe";

    fn verdict(rules: &[&str]) -> Firewall {
        judge(rules.iter().map(|r| r.to_string()), EXE, |p| p.replace("%ProgramFiles%", r"C:\Program Files"))
    }

    #[test]
    fn rules_are_read_the_way_windows_writes_them() {
        let other = r"v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=6|App=C:\Program Files\Other\other.exe|Name=Other|";
        let ours = r"v2.31|Action=Allow|Active=TRUE|Dir=In|RA4=LocalSubnet|RA6=LocalSubnet|App=C:\Program Files\DROPPER\dropper.exe|Name=DROPPER|";
        let through_settings = r"v2.31|Action=Allow|Active=TRUE|Dir=In|App=%ProgramFiles%\DROPPER\DROPPER.EXE|Name=DROPPER|";
        assert_eq!(verdict(&[]), Firewall::Missing);
        assert_eq!(verdict(&[other]), Firewall::Missing);
        assert_eq!(verdict(&[other, ours]), Firewall::Open);
        assert_eq!(verdict(&[through_settings]), Firewall::Open);
        assert_eq!(verdict(&[&ours.replace("TRUE", "FALSE")]), Firewall::Missing);
        assert_eq!(verdict(&[&ours.replace("Dir=In", "Dir=Out")]), Firewall::Missing);
        assert_eq!(verdict(&[ours, &ours.replace("Action=Allow", "Action=Block")]), Firewall::Blocked);
    }
}
