//! Settings: one page per kind of setting; each page finds the programs that
//! handle it and the user picks which to use. Volume and brightness are
//! controlled directly.

mod sidebar;
mod tools;

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use heroui::prelude::*;
use tools::{Entry, Native, PAGES};


#[derive(Default)]
struct PageState {
    entries: Vec<Entry>,
    labels: Vec<String>,
    sel: usize,
    custom: Vec<String>,
}

struct Settings {
    page: usize,
    pages: Vec<PageState>,
    cfg: toml_edit::DocumentMut,
    status: String,
    volume: f64,
    muted: bool,
    volume_ok: bool,
    brightness: f64,
    brightness_ok: bool,
    network: String,
    gen_vol: u64,
    gen_bri: u64,
    pending: bool,
    /// HeroPortal installed, and its warm mode.
    portal: Option<bool>,
    /// HeroBridge installed, and whether it is on.
    bridge: Option<bool>,
}

#[derive(Clone)]
enum Msg {
    Page(usize),
    Pick(usize, usize),
    Open,
    Choose,
    Chosen(usize, Vec<PathBuf>),
    Forget,
    Volume(f64),
    Mute(bool),
    ApplyVolume(u64),
    Brightness(f64),
    ApplyBrightness(u64),
    Loaded { volume: Option<(f64, bool)>, brightness: Option<f64>, network: String },
    Saved(Result<(), String>),
    Refresh,
    WarmPortal(bool),
    Bridge(bool),
}

fn config_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_default()
        .join("hero/settings.toml")
}

fn run(bin: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(bin).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn read_volume(n: Native) -> Option<(f64, bool)> {
    match n {
        Native::Wpctl => tools::parse_wpctl(&run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])?),
        Native::Pactl => {
            let v = tools::parse_percent(&run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])?)?;
            let m = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])?.contains("yes");
            Some((v, m))
        }
        Native::Amixer => {
            let o = run("amixer", &["sget", "Master"])?;
            Some((tools::parse_percent(&o)?, o.contains("[off]")))
        }
    }
}

/// HeroPortal's warm mode, None when it isn't installed.
/// Whether HeroBridge is on, None when it isn't installed.
fn bridge_on() -> Option<bool> {
    run("herobridge", &["status"]).map(|o| o.starts_with("on"))
}

fn portal_warm() -> Option<bool> {
    run("heroportal", &["warm", "status"]).map(|o| o.trim() == "on")
}

fn read_brightness() -> Option<f64> {
    // "device,class,value,percent%,max"
    let o = run("brightnessctl", &["-m"])?;
    tools::parse_percent(o.lines().next()?.rsplit(',').nth(1)?)
}

impl Settings {
    fn new() -> Self {
        let cfg = std::fs::read_to_string(config_path()).ok().and_then(|t| t.parse().ok()).unwrap_or_default();
        let mut s = Settings {
            page: 0,
            pages: Vec::new(),
            cfg,
            status: String::new(),
            volume: 0.0,
            muted: false,
            volume_ok: false,
            brightness: 0.0,
            brightness_ok: false,
            network: String::new(),
            gen_vol: 0,
            gen_bri: 0,
            pending: false,
            portal: portal_warm(),
            bridge: bridge_on(),
        };
        for p in PAGES {
            let custom: Vec<String> = s.cfg.get(p.id).and_then(|t| t.get("custom")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            let entries = tools::found(p, &custom);
            let want = s.cfg.get(p.id).and_then(|t| t.get("backend")).and_then(|v| v.as_str()).unwrap_or("");
            let sel = entries.iter().position(|e| e.key == want).unwrap_or(0);
            let labels = entries.iter().map(|e| e.label.clone()).collect();
            s.pages.push(PageState { entries, labels, sel, custom });
        }
        s
    }

    fn current(&self, page: usize) -> Option<&Entry> {
        let p = self.pages.get(page)?;
        p.entries.get(p.sel)
    }

    fn native(&self, page: usize) -> Option<Native> {
        self.current(page)?.native
    }

    fn sound_native(&self) -> Option<Native> {
        self.native(PAGES.iter().position(|p| p.id == "sound")?)
    }

    fn reload(&self) -> Task<Msg> {
        let sound = self.sound_native();
        Task::perform(move || gather(sound))
    }
}

fn gather(sound: Option<Native>) -> Msg {
    Msg::Loaded {
            volume: sound.and_then(read_volume),
            brightness: read_brightness(),
            network: run("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
                .map(|o| {
                    o.lines()
                        .filter(|l| !l.starts_with("lo:"))
                        .map(|l| l.split(':').next().unwrap_or("").to_owned())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
    }
}

impl Settings {
    fn save(&mut self) -> Task<Msg> {
        let text = self.cfg.to_string();
        Task::perform(move || {
            let path = config_path();
            let r = (|| {
                std::fs::create_dir_all(path.parent().ok_or("no config folder")?).map_err(|e| e.to_string())?;
                let tmp = path.with_extension("toml.tmp");
                std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
            })();
            Msg::Saved(r)
        })
    }

    fn remember(&mut self, page: usize) {
        let id = PAGES[page].id;
        let p = &self.pages[page];
        let key = p.entries.get(p.sel).map(|e| e.key.clone()).unwrap_or_default();
        let custom: toml_edit::Array = p.custom.iter().map(String::as_str).collect();
        let t = self.cfg.entry(id).or_insert_with(|| toml_edit::table());
        if let Some(t) = t.as_table_mut() {
            t["backend"] = toml_edit::value(key);
            t["custom"] = toml_edit::value(custom);
        }
    }

    fn debounce(&mut self, vol: bool) -> Task<Msg> {
        self.pending = true;
        let g = if vol {
            self.gen_vol += 1;
            self.gen_vol
        } else {
            self.gen_bri += 1;
            self.gen_bri
        };
        Task::perform(move || {
            std::thread::sleep(Duration::from_millis(120));
            if vol { Msg::ApplyVolume(g) } else { Msg::ApplyBrightness(g) }
        })
    }
}

impl App for Settings {
    type Message = Msg;

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Page(i) => {
                self.page = i;
                self.status.clear();
                return self.reload();
            }
            Msg::Pick(page, i) => {
                if let Some(p) = self.pages.get_mut(page) {
                    p.sel = i.min(p.entries.len().saturating_sub(1));
                }
                self.remember(page);
                return Task::batch([self.save(), self.reload()]);
            }
            Msg::Open => {
                let Some(e) = self.current(self.page).cloned() else { return Task::none() };
                match Command::new(&e.bin).args(&e.args).spawn() {
                    Ok(mut c) => {
                        self.status = format!("Opened {}", e.label);
                        std::thread::spawn(move || {
                            let _ = c.wait();
                        });
                    }
                    Err(err) => self.status = format!("Could not start {}: {err}", e.label),
                }
            }
            Msg::Choose => {
                let page = self.page;
                return heroui::file_dialog::open(
                    heroui::file_dialog::Options {
                        title: format!("Choose a program for {}", PAGES[page].title),
                        folder: Some(PathBuf::from("/usr/bin")),
                        accept: Some("Use".into()),
                        ..Default::default()
                    },
                    move |paths| Msg::Chosen(page, paths),
                );
            }
            Msg::Chosen(page, paths) => {
                let Some(path) = paths.into_iter().next().map(|p| p.to_string_lossy().into_owned()) else { return Task::none() };
                if tools::which(&path).is_none() {
                    self.status = format!("{path} is not a program you can run");
                    return Task::none();
                }
                let p = &mut self.pages[page];
                if !p.custom.contains(&path) {
                    p.custom.push(path.clone());
                }
                let page_def = &PAGES[page];
                let key = path;
                p.entries = tools::found(page_def, &p.custom);
                p.labels = p.entries.iter().map(|e| e.label.clone()).collect();
                p.sel = p.entries.iter().position(|e| e.key == key).unwrap_or(0);
                self.remember(page);
                return self.save();
            }
            Msg::Forget => {
                let page = self.page;
                let p = &mut self.pages[page];
                if let Some(e) = p.entries.get(p.sel).filter(|e| e.custom) {
                    let key = e.key.clone();
                    p.custom.retain(|c| *c != key);
                    p.entries = tools::found(&PAGES[page], &p.custom);
                    p.labels = p.entries.iter().map(|e| e.label.clone()).collect();
                    p.sel = 0;
                    self.remember(page);
                    return self.save();
                }
            }
            Msg::Volume(v) => {
                self.volume = v;
                return self.debounce(true);
            }
            Msg::Mute(m) => {
                self.muted = m;
                return self.debounce(true);
            }
            Msg::ApplyVolume(g) => {
                self.pending = false;
                if g != self.gen_vol {
                    return Task::none();
                }
                let (Some(n), v, m) = (self.sound_native(), self.volume.round() as i64, self.muted) else { return Task::none() };
                return Task::perform(move || {
                    let pct = format!("{v}%");
                    match n {
                        Native::Wpctl => {
                            run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", v as f64 / 100.0)]);
                            run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", if m { "1" } else { "0" }]);
                        }
                        Native::Pactl => {
                            run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &pct]);
                            run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", if m { "1" } else { "0" }]);
                        }
                        Native::Amixer => {
                            run("amixer", &["-q", "sset", "Master", &pct]);
                            run("amixer", &["-q", "sset", "Master", if m { "mute" } else { "unmute" }]);
                        }
                    }
                    Msg::Saved(Ok(()))
                });
            }
            Msg::Brightness(v) => {
                self.brightness = v.max(1.0);
                return self.debounce(false);
            }
            Msg::ApplyBrightness(g) => {
                self.pending = false;
                if g != self.gen_bri {
                    return Task::none();
                }
                let v = self.brightness.round() as i64;
                return Task::perform(move || {
                    run("brightnessctl", &["set", &format!("{v}%")]);
                    Msg::Saved(Ok(()))
                });
            }
            Msg::Refresh => return self.reload(),
            Msg::Bridge(on) => {
                self.bridge = Some(on);
                return Task::perform(move || {
                    let ok = run("herobridge", &[if on { "on" } else { "off" }]).is_some();
                    Msg::Saved(if ok { Ok(()) } else { Err("herobridge failed".into()) })
                });
            }
            Msg::WarmPortal(on) => {
                self.portal = Some(on);
                return Task::perform(move || {
                    let ok = run("heroportal", &["warm", if on { "on" } else { "off" }]).is_some();
                    Msg::Saved(if ok { Ok(()) } else { Err("heroportal warm failed".into()) })
                });
            }
            Msg::Loaded { volume, brightness, network } => {
                self.network = network;
                if self.pending {
                    return Task::none();
                }
                if let Some((v, m)) = volume {
                    self.volume = v.min(100.0);
                    self.muted = m;
                }
                self.volume_ok = volume.is_some();
                if let Some(b) = brightness {
                    self.brightness = b;
                }
                self.brightness_ok = brightness.is_some();
            }
            Msg::Saved(r) => {
                if let Err(e) = r {
                    self.status = format!("Could not save: {e}");
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<Self, Msg> {
        let rows: Vec<sidebar::Row> = PAGES.iter().map(|p| sidebar::Row::Page { icon: p.id, name: p.title }).collect();
        let h = sidebar::height(&rows);
        row(vec![
            column(vec![
                heading("Settings").fixed(40),
                sidebar::sidebar(rows, |s: &Settings| s.page, Msg::Page).fixed(h),
                spacer(),
            ])
            .fixed(190),
            column((0..PAGES.len()).map(page).collect()),
        ])
        .padding(16)
        .spacing(20)
    }

    fn subscriptions(&self) -> Vec<Subscription<Msg>> {
        vec![Subscription::every(Duration::from_secs(3), Msg::Refresh)]
    }
}

fn speed_page(i: usize) -> Element<Settings, Msg> {
    let def = &PAGES[i];
    column(vec![
        heading(def.title).fixed(40),
        caption(def.about).fixed(26),
        spacer().fixed(12),
        row(vec![
            label("Open and save dialogs").fixed(200),
            toggle("Keep ready", |s: &Settings| s.portal == Some(true), Msg::WarmPortal).fixed(150).enabled(|s: &Settings| s.portal.is_some()),
        ])
        .fixed(34)
        .spacing(10),
        caption("HeroPortal keeps its backend running with a dialog already started, so file dialogs open without the cold start (about 10 MB resident).").fixed(26),
        caption("HeroPortal is not installed.").fixed(26).visible(|s: &Settings| s.portal.is_none()),
        spacer().fixed(12),
        row(vec![
            label("Hyprland tools").fixed(200),
            toggle("Bridge", |s: &Settings| s.bridge == Some(true), Msg::Bridge).fixed(150).enabled(|s: &Settings| s.bridge.is_some()),
        ])
        .fixed(34)
        .spacing(10),
        caption("HeroBridge lets bars, widgets and scripts written for Hyprland work on HeroWM (about 3 MB resident).").fixed(26),
        caption("Restart HeroBar afterwards so that what it starts can find the bridge.").fixed(26),
        caption("HeroBridge is not installed.").fixed(26).visible(|s: &Settings| s.bridge.is_none()),
        spacer(),
        text(|s: &Settings| s.status.clone()).fixed(26),
    ])
    .transition(move |s: &Settings| s.page == i)
}

fn page(i: usize) -> Element<Settings, Msg> {
    let def = &PAGES[i];
    if def.id == "speed" {
        return speed_page(i);
    }
    let mut rows = vec![
        heading(def.title).fixed(40),
        caption(def.about).fixed(26),
        row(vec![
            label("Program").fixed(110),
            dropdown(move |s: &Settings| &s.pages[i].labels[..], move |s: &Settings| s.pages[i].sel, move |j| Msg::Pick(i, j)),
            button("Choose a program...", Msg::Choose).fixed(170),
        ])
        .fixed(34)
        .spacing(10),
        text(move |s: &Settings| match s.current(i) {
            None => "None of the known programs is installed. Install one, or choose a program yourself.".to_owned(),
            Some(e) if e.custom => format!("Using {}", e.bin),
            Some(e) => format!("Using {}.", e.label),
        })
        .fixed(26),
        text(move |s: &Settings| {
            let have = &s.pages[i].entries;
            let missing: Vec<&str> = def.tools.iter().filter(|t| !have.iter().any(|e| !e.custom && e.label == t.name)).map(|t| t.name).collect();
            if missing.is_empty() { String::new() } else { format!("Known, not installed: {}", missing.join(", ")) }
        })
        .fixed(26),
        row(vec![
            primary_button("Open", Msg::Open).fixed(110).enabled(move |s: &Settings| s.current(i).is_some()),
            button("Forget this program", Msg::Forget)
                .fixed(170)
                .visible(move |s: &Settings| s.current(i).is_some_and(|e| e.custom)),
            spacer(),
        ])
        .fixed(34)
        .spacing(10),
        spacer().fixed(12),
    ];
    match def.id {
        "sound" => {
            rows.push(
                row(vec![
                    label("Volume").fixed(110),
                    slider(0.0..=100.0, |s: &Settings| s.volume, Msg::Volume),
                    text(|s: &Settings| format!("{}%", s.volume.round() as i64)).fixed(50),
                    toggle("Mute", |s: &Settings| s.muted, Msg::Mute).fixed(110),
                ])
                .fixed(34)
                .spacing(10)
                .visible(|s: &Settings| s.sound_native().is_some() && s.volume_ok),
            );
            rows.push(
                caption("Could not read the volume. Is the sound server running?")
                    .fixed(26)
                    .visible(|s: &Settings| s.sound_native().is_some() && !s.volume_ok),
            );
        }
        "display" => rows.push(
            row(vec![
                label("Brightness").fixed(110),
                slider(1.0..=100.0, |s: &Settings| s.brightness, Msg::Brightness),
                text(|s: &Settings| format!("{}%", s.brightness.round() as i64)).fixed(50),
            ])
            .fixed(34)
            .spacing(10)
            .visible(|s: &Settings| s.brightness_ok),
        ),
        "network" => rows.push(
            text(|s: &Settings| {
                if s.network.is_empty() { "Not connected.".to_owned() } else { format!("Connected: {}", s.network) }
            })
            .fixed(26),
        ),
        _ => {}
    }
    rows.push(spacer());
    rows.push(text(|s: &Settings| s.status.clone()).fixed(26));
    column(rows).transition(move |s: &Settings| s.page == i)
}

fn main() {
    heroui::simple_args("herosettings", env!("CARGO_PKG_VERSION"), "Settings: system settings, using whichever programs you have.");
    let mut s = Settings::new();
    let _ = s.update(gather(s.sound_native()));
    heroui::run(s, heroui::Settings::new("Settings").size(840, 640).class("herosettings")).unwrap();
}
