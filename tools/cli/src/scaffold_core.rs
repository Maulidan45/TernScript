//! Shared source-only basic starter. Windows preview uses a deliberately
//! restricted local destination grammar rather than DOS/UNC/ADS path syntax.
use crate::manifest::valid_name;

pub const BASIC_SOURCE: &str = "print(\"Hello, TernScript!\")\n";
pub fn basic_manifest(name: &str) -> String {
    let name = if valid_name(name) { name } else { "app" };
    format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[permissions]\nnetwork_listen = []\ndatabase_memory = false\nui_dom = false\ntask_schedule = false\n")
}

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
pub enum WindowsStarter {
    New(String),
    NewFullstack(String, u16),
    InitHere,
    InitChild(String),
}
#[cfg(any(windows, test))]
fn local_name(raw: &str) -> bool {
    if !valid_name(raw) {
        return false;
    }
    let name = raw.to_ascii_uppercase();
    !matches!(name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(name.len() == 4
            && (name.starts_with("COM") || name.starts_with("LPT"))
            && name.as_bytes()[3].is_ascii_digit())
}
#[cfg(any(windows, test))]
pub fn windows_starter(command: &str, args: &[String]) -> Result<WindowsStarter, String> {
    let usage = "Windows: ternscript new NAME [--template basic|fullstack] [--backend-port PORT] | ternscript init [.|NAME]; local ASCII project name required";
    if command == "new"
        && args
            .windows(2)
            .any(|x| x[0] == "--template" && x[1] == "fullstack")
    {
        let mut name = None;
        let mut template = false;
        let mut port = None;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--template" if !template && it.next().is_some_and(|t| t == "fullstack") => {
                    template = true
                }
                "--backend-port" if port.is_none() => {
                    let p = it.next().ok_or(usage)?;
                    port = Some(
                        p.parse::<u16>()
                            .ok()
                            .filter(|n| *n >= 1024 && n.to_string() == *p)
                            .ok_or(usage)?,
                    );
                }
                x if name.is_none() && local_name(&x.replace('-', "_")) => {
                    name = Some(x.to_owned())
                }
                _ => return Err(usage.into()),
            }
        }
        if template {
            return Ok(WindowsStarter::NewFullstack(
                name.ok_or(usage)?,
                port.unwrap_or(8097),
            ));
        }
        return Err(usage.into());
    }
    match (command, args) {
        ("new", [name]) if local_name(name) => Ok(WindowsStarter::New(name.clone())),
        ("new", [name, flag, template])
            if local_name(name) && flag == "--template" && template == "basic" =>
        {
            Ok(WindowsStarter::New(name.clone()))
        }
        ("init", []) => Ok(WindowsStarter::InitHere),
        ("init", [name]) if name == "." => Ok(WindowsStarter::InitHere),
        ("init", [name]) if local_name(name) => Ok(WindowsStarter::InitChild(name.clone())),
        _ => Err(usage.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }
    #[test]
    fn starter_grammar() {
        assert_eq!(
            windows_starter("new", &args(&["MyApp"])),
            Ok(WindowsStarter::New("MyApp".into()))
        );
        assert_eq!(
            windows_starter("new", &args(&["MyApp", "--template", "basic"])),
            Ok(WindowsStarter::New("MyApp".into()))
        );
        assert_eq!(windows_starter("init", &[]), Ok(WindowsStarter::InitHere));
        assert_eq!(
            windows_starter("init", &args(&["."])),
            Ok(WindowsStarter::InitHere)
        );
        assert_eq!(
            windows_starter("init", &args(&["App_2"])),
            Ok(WindowsStarter::InitChild("App_2".into()))
        );
        for bad in [
            "",
            "..",
            "../app",
            "a/b",
            "a\\b",
            "C:app",
            "C:\\app",
            "\\\\server\\share",
            "NUL",
            "Con",
            "a.",
            "a ",
            "a:stream",
            "Lpt9",
            "COM0",
            "COM1",
            "a-b",
            "ápp",
            "std",
        ] {
            assert!(windows_starter("new", &args(&[bad])).is_err(), "{bad}");
            assert!(windows_starter("init", &args(&[bad])).is_err(), "{bad}");
        }
        assert_eq!(
            windows_starter("new", &args(&["my-web", "--template", "fullstack"])),
            Ok(WindowsStarter::NewFullstack("my-web".into(), 8097))
        );
        assert_eq!(
            windows_starter(
                "new",
                &args(&[
                    "--template",
                    "fullstack",
                    "my-web",
                    "--backend-port",
                    "9000"
                ])
            ),
            Ok(WindowsStarter::NewFullstack("my-web".into(), 9000))
        );
        for bad in ["NUL", "../evil", "a:stream", "C:\\project", "-bad"] {
            assert!(windows_starter("new", &args(&[bad, "--template", "fullstack"])).is_err());
        }
        assert!(windows_starter(
            "new",
            &args(&["App", "--template", "fullstack", "--backend-port", "08097"])
        )
        .is_err());
        assert!(windows_starter("new", &args(&["app", "--backend-port", "8097"])).is_err());
        assert!(windows_starter("init", &args(&["a", "b"])).is_err());
    }
    #[test]
    fn shared_payload_is_inert() {
        let p = crate::manifest::Manifest::parse(&basic_manifest("Test_1")).unwrap();
        assert_eq!(p.name.as_deref(), Some("Test_1"));
        assert!(!p.has_capability_grants());
        let p = crate::manifest::Manifest::parse(&basic_manifest("\"bad")).unwrap();
        assert_eq!(p.name.as_deref(), Some("app"));
        assert!(!p.has_capability_grants());
        assert_eq!(BASIC_SOURCE, "print(\"Hello, TernScript!\")\n");
    }
}
