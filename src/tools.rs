//! The programs each page can use, and finding them.

use std::path::{Path, PathBuf};

/// What a program does for its page besides opening.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Native {
    Wpctl,
    Pactl,
    Amixer,
}

pub struct Def {
    pub bin: &'static str,
    pub args: &'static [&'static str],
    pub name: &'static str,
    pub native: Option<Native>,
}

const fn d(name: &'static str, bin: &'static str, args: &'static [&'static str]) -> Def {
    Def { bin, args, name, native: None }
}

const fn n(name: &'static str, bin: &'static str, native: Native) -> Def {
    Def { bin, args: &[], name, native: Some(native) }
}

pub struct PageDef {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub tools: &'static [Def],
}

pub const PAGES: &[PageDef] = &[
    PageDef {
        id: "appearance",
        title: "Appearance",
        about: "Theme, bar, launcher, wallpaper and notifications. These are customized only in Appearance.",
        tools: &[
            d("HeroAppearance", "heroappearance", &[]),
            d("XFCE Appearance", "xfce4-appearance-settings", &[]),
            d("LXAppearance", "lxappearance", &[]),
            d("GNOME Appearance", "gnome-control-center", &["background"]),
        ],
    },
    PageDef {
        id: "display",
        title: "Display",
        about: "Screens, resolution, scale and position.",
        tools: &[
            d("wdisplays", "wdisplays", &[]),
            d("XFCE Display", "xfce4-display-settings", &[]),
            d("ARandR", "arandr", &[]),
            d("nwg-displays", "nwg-displays", &[]),
            d("GNOME Displays", "gnome-control-center", &["display"]),
        ],
    },
    PageDef {
        id: "sound",
        title: "Sound",
        about: "Volume and sound devices.",
        tools: &[
            n("WirePlumber (wpctl)", "wpctl", Native::Wpctl),
            n("PulseAudio (pactl)", "pactl", Native::Pactl),
            n("ALSA (amixer)", "amixer", Native::Amixer),
            d("PulseAudio Volume Control", "pavucontrol", &[]),
            d("qpwgraph", "qpwgraph", &[]),
            d("GNOME Sound", "gnome-control-center", &["sound"]),
        ],
    },
    PageDef {
        id: "network",
        title: "Network",
        about: "Wi-Fi, wired and VPN connections.",
        tools: &[
            d("Connection Editor", "nm-connection-editor", &[]),
            d("ConnMan", "connman-gtk", &[]),
            d("GNOME Network", "gnome-control-center", &["network"]),
        ],
    },
    PageDef {
        id: "bluetooth",
        title: "Bluetooth",
        about: "Pair and manage Bluetooth devices.",
        tools: &[
            d("Blueman", "blueman-manager", &[]),
            d("GNOME Bluetooth", "gnome-control-center", &["bluetooth"]),
        ],
    },
    PageDef {
        id: "keyboard",
        title: "Keyboard",
        about: "Layouts, repeat rate and shortcuts.",
        tools: &[
            d("XFCE Keyboard", "xfce4-keyboard-settings", &[]),
            d("GNOME Keyboard", "gnome-control-center", &["keyboard"]),
        ],
    },
    PageDef {
        id: "mouse",
        title: "Mouse",
        about: "Pointer speed, buttons and touchpad.",
        tools: &[
            d("XFCE Mouse", "xfce4-mouse-settings", &[]),
            d("GNOME Mouse", "gnome-control-center", &["mouse"]),
        ],
    },
    PageDef {
        id: "power",
        title: "Power",
        about: "Sleep, screen blanking and battery.",
        tools: &[
            d("XFCE Power Manager", "xfce4-power-manager-settings", &[]),
            d("GNOME Power", "gnome-control-center", &["power"]),
        ],
    },
    PageDef {
        id: "apps",
        title: "Default apps",
        about: "Which program opens which kind of file.",
        tools: &[
            d("XFCE Default Applications", "xfce4-mime-settings", &[]),
            d("Preferred Applications", "exo-preferences", &[]),
            d("GNOME Default Apps", "gnome-control-center", &["default-apps"]),
        ],
    },
    PageDef {
        id: "speed",
        title: "Speed",
        about: "Keep parts of the desktop ready so they open faster, for a few MB of memory each. Off by default.",
        tools: &[],
    },
    PageDef {
        id: "printers",
        title: "Printers",
        about: "Add and manage printers.",
        tools: &[
            d("Printer Settings", "system-config-printer", &[]),
            d("GNOME Printers", "gnome-control-center", &["printers"]),
        ],
    },
];

/// One choice in a page's dropdown.
#[derive(Clone)]
pub struct Entry {
    /// Stored in the config: the program's name or full path.
    pub key: String,
    pub label: String,
    pub bin: String,
    pub args: Vec<String>,
    pub native: Option<Native>,
    pub custom: bool,
}

pub fn which(bin: &str) -> Option<PathBuf> {
    if bin.contains('/') {
        let p = PathBuf::from(bin);
        return is_exec(&p).then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(bin)).find(|p| is_exec(p))
}

fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// The installed tools of a page, then the user's own programs.
pub fn found(page: &PageDef, custom: &[String]) -> Vec<Entry> {
    let mut v: Vec<Entry> = page
        .tools
        .iter()
        .filter(|t| which(t.bin).is_some())
        .map(|t| Entry {
            key: format!("{}{}", t.bin, t.args.iter().map(|a| format!(" {a}")).collect::<String>()),
            label: t.name.to_owned(),
            bin: t.bin.to_owned(),
            args: t.args.iter().map(|a| (*a).to_owned()).collect(),
            native: t.native,
            custom: false,
        })
        .collect();
    for c in custom {
        let name = Path::new(c).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| c.clone());
        v.push(Entry { key: c.clone(), label: format!("{name} (yours)"), bin: c.clone(), args: vec![], native: None, custom: true });
    }
    v
}

/// "wpctl get-volume" style output to (percent, muted).
pub fn parse_wpctl(s: &str) -> Option<(f64, bool)> {
    let v: f64 = s.split_whitespace().nth(1)?.parse().ok()?;
    Some((v * 100.0, s.contains("[MUTED]")))
}

/// The first "NN%" in the text.
pub fn parse_percent(s: &str) -> Option<f64> {
    let i = s.find('%')?;
    let head = &s[..i];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |p| p + 1);
    head[start..].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(parse_wpctl("Volume: 0.45 [MUTED]\n"), Some((45.0, true)));
        assert_eq!(parse_wpctl("Volume: 1.00\n"), Some((100.0, false)));
        assert_eq!(parse_percent("Volume: front-left: 29491 /  45% / -20.00 dB"), Some(45.0));
        assert_eq!(parse_percent("  Front Left: Playback 30 [60%] [on]"), Some(60.0));
        assert_eq!(parse_percent("nothing"), None);
    }
}
