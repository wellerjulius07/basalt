//! Windows: nur ein Basalt zur Zeit, und das Menü am Taskleisten-Symbol.
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
use windows::core::{HSTRING, Interface, Result, w};

const MAX: u64 = 1 << 20;

/// Leitung zum laufenden Basalt; je Einstellungsordner eine
pub fn line_name(home: &Path, kind: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    home.to_string_lossy().to_lowercase().hash(&mut h);
    format!(r"\\.\pipe\basalt-{kind}-{:016x}", h.finish())
}

/// Belegt die Leitung. `None`: ein anderes Basalt hat sie schon.
pub fn claim(name: &str) -> Option<File> {
    let h = unsafe { CreateNamedPipeW(&HSTRING::from(name), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, None) };
    // Sicher: das Handle ist gültig und gehört ab hier nur dieser Datei
    (!h.is_invalid()).then(|| unsafe { File::from_raw_handle(h.0) })
}

/// Nimmt Nachrichten an, eine je Verbindung, und schickt die Antwort zurück.
pub fn serve(pipe: File, mut on: impl FnMut(Vec<String>) -> String + Send + 'static) {
    std::thread::spawn(move || {
        let h = HANDLE(pipe.as_raw_handle());
        loop {
            match unsafe { ConnectNamedPipe(h, None) } {
                Err(e) if e.code() != ERROR_PIPE_CONNECTED.to_hresult() => std::thread::sleep(Duration::from_millis(100)),
                _ => {
                    let mut l = String::new();
                    if BufReader::new((&pipe).take(MAX)).read_line(&mut l).is_ok() {
                        if let Ok(a) = serde_json::from_str::<Vec<String>>(&l) {
                            let _ = writeln!(&pipe, "{}", on(a).replace('\n', " "));
                            let _ = unsafe { FlushFileBuffers(h) };
                        }
                    }
                }
            }
            let _ = unsafe { DisconnectNamedPipe(h) };
        }
    });
}

/// Schickt Startangaben an das laufende Basalt. Antwort ist leer oder eine Fehlermeldung.
/// `None`: es läuft keines.
pub fn send(name: &str, a: &[String]) -> Option<String> {
    let mut tries = 0;
    let f = loop {
        match File::options().read(true).write(true).open(name) {
            Ok(f) => break f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            // gerade im Gespräch mit einem anderen Start
            Err(_) if tries < 60 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Some(format!("Basalt antwortet nicht: {e}")),
        }
    };
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let mut r = String::new();
    let ok = writeln!(&f, "{}", serde_json::json!(a)).and_then(|_| BufReader::new(&f).read_line(&mut r));
    Some(match ok {
        Ok(n) if n > 0 => r.trim().into(),
        _ => "Basalt antwortet nicht.".into(),
    })
}

/// Startet Basalt noch einmal mit einer Angabe
pub fn spawn(arg: &str) {
    if let Ok(c) = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(arg).spawn()) {
        // das Schnellfeld darf sich nach vorn stellen
        let _ = unsafe { AllowSetForegroundWindow(c.id()) };
    }
}

/// Wartet auf Strg+Alt+N und öffnet das Schnellfeld, gleicht nebenher mit dem Handy ab. Einer genügt.
pub fn helper(home: &Path) {
    let Some(_line) = claim(&line_name(home, "helfer")) else { return };
    let h = home.to_path_buf();
    std::thread::spawn(move || crate::sync::run(h));
    // nach dem Anmelden kann die Tastenkombination kurz noch belegt sein
    while unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'N' as u32) }.is_err() {
        std::thread::sleep(Duration::from_secs(3));
    }
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
        if m.message == WM_HOTKEY {
            spawn("--quick");
        }
    }
}

fn link(title: &str, args: &str) -> Result<IShellLinkW> {
    let exe = HSTRING::from(std::env::current_exe().unwrap_or_default().as_os_str());
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&exe)?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetIconLocation(&exe, 0)?;
        let s: IPropertyStore = l.cast()?;
        s.SetValue(&PKEY_Title, &PROPVARIANT::from(title))?;
        s.Commit()?;
        Ok(l)
    }
}

fn args_of(l: &IShellLinkW) -> String {
    let mut b = [0u16; 2048];
    let _ = unsafe { l.GetArguments(&mut b) };
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Rechtsklick auf das Symbol: feste Befehle und zuletzt geöffnete Notizen (Name, Startangaben)
pub fn jump_list(recent: &[(String, String)]) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        let mut slots = 0;
        let gone: IObjectArray = d.BeginList(&mut slots)?;
        // Windows lehnt die ganze Gruppe ab, wenn etwas dabei ist, das der Mensch entfernt hat
        let gone: Vec<String> = (0..gone.GetCount()?).filter_map(|i| gone.GetAt::<IShellLinkW>(i).ok()).map(|l| args_of(&l)).collect();
        let c: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (t, a) in recent.iter().filter(|r| !gone.contains(&r.1)) {
            c.AddObject(&link(t, a)?)?;
        }
        if c.GetCount()? > 0 {
            // schlägt fehl, wenn „zuletzt geöffnet“ in Windows abgeschaltet ist; die Befehle bleiben trotzdem
            let _ = d.AppendCategory(w!("Zuletzt geöffnet"), &c);
        }
        let c: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (t, a) in [("Neue Notiz", "--new"), ("Heutige Tagesnotiz", "--today"), ("Suchen", "--search"), ("Schnellnotiz", "--quick")] {
            c.AddObject(&link(t, a)?)?;
        }
        d.AddUserTasks(&c)?;
        d.CommitList()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_line_many_starts() {
        let name = line_name(&std::env::temp_dir().join(format!("leitung-{}", std::process::id())), "test");
        assert_eq!(send(&name, &["--new".into()]), None);
        let pipe = claim(&name).unwrap();
        assert!(claim(&name).is_none());
        serve(pipe, |a| if a[0] == "--note" { String::new() } else { a.join("|") });
        // gleichzeitig, mit Umlauten, Anführungszeichen und Zeilenumbruch
        let all: Vec<_> = (0..8).map(|i| { let n = name.clone(); std::thread::spawn(move || send(&n, &[format!("Größe \"{i}\"\nü"), "x".into()])) }).collect();
        for (i, t) in all.into_iter().enumerate() {
            assert_eq!(t.join().unwrap(), Some(format!("Größe \"{i}\" ü|x")));
        }
        assert_eq!(send(&name, &["--note".into(), "a".into()]), Some(String::new()));
    }
}
