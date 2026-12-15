mod assets;
mod compx;
mod device;
mod du;
mod gfx;
mod hid;
mod kbd;
mod model;
mod models;
mod sino;
mod ui;
mod bd;
mod dc;
mod dg;
mod g5;
mod pxi;
mod mo;
mod xy;
mod daemon;
mod pointer;
mod report;
mod tft;

use eframe::egui;
use std::path::PathBuf;

use gfx::{Canvas, Fonts};
use ui::{Input, KeyEv, Lang, Request, Res, State, WIN_H, WIN_W};

const APP_NAME: &str = "Dragonize";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const TAHOMA: &[u8] = include_bytes!("../assets/fonts/tahoma.ttf");
const TAHOMA_BOLD: &[u8] = include_bytes!("../assets/fonts/tahomabd.ttf");
const CJK: &[u8] = include_bytes!("../assets/fonts/NotoSansCJKtc-Regular-subset.otf");
const CJK_BOLD: &[u8] = include_bytes!("../assets/fonts/NotoSansCJKtc-Bold-subset.otf");

/// The original UI resolved CJK text to Microsoft JhengHei through font
/// linking. When that face is installed it is used for an exact match;
/// otherwise the bundled Noto Sans CJK TC subset keeps the AppImage self-contained.
fn find_font(names: &[&str]) -> Option<&'static [u8]> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let dirs = [
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
        home.join(".local/share/fonts"),
        home.join(".fonts"),
    ];
    for d in dirs {
        let mut stack = vec![d];
        while let Some(dir) = stack.pop() {
            let rd = match std::fs::read_dir(&dir) {
                Ok(rd) => rd,
                Err(e) => {
                    if std::env::var_os("M801_DEBUG_FONTS").is_some() {
                        eprintln!("font dir {}: {e}", dir.display());
                    }
                    continue;
                }
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                    if names.iter().any(|w| n.eq_ignore_ascii_case(w)) {
                        if std::env::var_os("M801_DEBUG_FONTS").is_some() {
                            eprintln!("font: {}", p.display());
                        }
                        if let Ok(b) = std::fs::read(&p) {
                            return Some(Box::leak(b.into_boxed_slice()));
                        }
                    }
                }
            }
        }
    }
    None
}

fn load_fonts(bundled_only: bool) -> Fonts {
    let sys = if bundled_only { None } else { find_font(&["msjh.ttc"]) };
    match sys {
        // msjh.ttc: index 0 = Microsoft JhengHei; there is no separate bold
        // file needed, GDI emboldened the linked face too.
        Some(b) => Fonts::new(TAHOMA, TAHOMA_BOLD, (b, 0), find_font(&["msjhbd.ttc"]).map(|b| (b, 0))),
        None => Fonts::new(TAHOMA, TAHOMA_BOLD, (CJK, 0), Some((CJK_BOLD, 0))),
    }
}

fn lang_file() -> PathBuf {
    model::config_dir().join("language")
}

fn initial_lang(cli: Option<&String>) -> Lang {
    if let Some(l) = cli.and_then(|c| Lang::from_code(c)) {
        return l;
    }
    if let Some(l) = std::env::var("M801_LANG").ok().and_then(|c| Lang::from_code(&c)) {
        return l;
    }
    if let Some(l) = std::fs::read_to_string(lang_file()).ok().and_then(|c| Lang::from_code(c.trim())) {
        return l;
    }
    // English by default; no locale guessing so every machine starts the same
    Lang::En
}

struct App {
    res: Res,
    state: State,
    canvas: Canvas,
    tex: Option<egui::TextureHandle>,
    last_click: Option<(std::time::Instant, (i32, i32))>,
    scale: f32,
    /// modifiers held after the last frame (Ctrl, Shift, Alt, Super): egui sends no key events for them
    mods: [bool; 4],
}

/// Key names of the modifiers in `App::mods` order (device.rs `key_usage`).
const MOD_KEYS: [&str; 4] = ["Ctrl", "Shift", "Alt", "Win"];

fn mods_of(m: &egui::Modifiers) -> [bool; 4] {
    // mac_cmd = the Super key on every platform (vendor/egui-winit)
    [m.ctrl, m.shift, m.alt, m.mac_cmd]
}

/// Key events for the modifiers that changed from `held` to `now`: presses first, releases after.
fn mod_events(held: &mut [bool; 4], now: [bool; 4], out: &mut Vec<KeyEv>) {
    for i in 0..4 {
        if now[i] != held[i] {
            out.push(KeyEv { name: MOD_KEYS[i].to_string(), pressed: now[i], repeat: false });
            held[i] = now[i];
        }
    }
}

impl App {
    fn gather_input(&mut self, ctx: &egui::Context) -> Input {
        let mut inp = Input::default();
        let scale = self.scale;
        ctx.input(|i| {
            if let Some(p) = i.pointer.latest_pos() {
                inp.mouse = ((p.x / scale).floor() as i32, (p.y / scale).floor() as i32);
            } else {
                inp.mouse = (-1, -1);
            }
            inp.down = i.pointer.primary_down();
            inp.pressed = i.pointer.primary_pressed();
            inp.released = i.pointer.primary_released();
            inp.right_pressed = i.pointer.secondary_pressed();
            inp.shift = i.modifiers.shift;
            inp.ctrl = i.modifiers.ctrl;
            inp.alt = i.modifiers.alt;
            inp.logo = i.modifiers.mac_cmd;
            for e in &i.events {
                match e {
                    egui::Event::Key { key, pressed, repeat, modifiers, .. } => {
                        // each key event carries the modifiers held with it: their presses / releases go first
                        mod_events(&mut self.mods, mods_of(modifiers), &mut inp.keys);
                        inp.keys.push(KeyEv { name: key.name().to_string(), pressed: *pressed, repeat: *repeat });
                    }
                    egui::Event::Text(t) => inp.text.push_str(t),
                    egui::Event::MouseWheel { delta, unit, .. } => {
                        let notches = match unit {
                            egui::MouseWheelUnit::Line => delta.y,
                            egui::MouseWheelUnit::Page => delta.y * 3.0,
                            egui::MouseWheelUnit::Point => delta.y / 50.0,
                        };
                        inp.wheel += notches.round() as i32;
                    }
                    _ => {}
                }
            }
            mod_events(&mut self.mods, mods_of(&i.modifiers), &mut inp.keys);
        });
        if inp.pressed {
            let now = std::time::Instant::now();
            if let Some((t, p)) = self.last_click {
                let near = (p.0 - inp.mouse.0).abs() < 4 && (p.1 - inp.mouse.1).abs() < 4;
                inp.double = near && now.duration_since(t).as_millis() < 450;
            }
            self.last_click = Some((now, inp.mouse));
        }
        inp
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let inp = self.gather_input(ctx);
        self.state.frame(&self.res, &mut self.canvas, inp);
        if self.state.lang_changed {
            self.state.lang_changed = false;
            self.res.strs = ui::Strings::load(self.state.lang);
            let _ = std::fs::create_dir_all(model::config_dir());
            let _ = std::fs::write(lang_file(), self.state.lang.code());
        }
        for r in std::mem::take(&mut self.state.requests) {
            match r {
                Request::Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                Request::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Request::Drag => ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag),
            }
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([WIN_W as usize, WIN_H as usize], &self.canvas.to_rgba_bytes());
        // nearest filtering keeps pixels crisp on HiDPI (integer scale)
        let opts = egui::TextureOptions::NEAREST;
        match &mut self.tex {
            Some(t) => t.set(img, opts),
            None => self.tex = Some(ctx.load_texture("canvas", img, opts)),
        }
        let tex = self.tex.as_ref().unwrap();
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let size = egui::vec2(WIN_W as f32 * self.scale, WIN_H as f32 * self.scale);
            ui.painter().image(
                tex.id(),
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// `MODE[,BRIGHTNESS[,SPEED[,COLOUR]]]`, the settings left out being kept as the keyboard has
/// them. Each is a number, as `--kbd-dump` prints them.
fn parse_light(spec: &str) -> Result<g5::Light, String> {
    let mut it = spec.split(',').map(str::trim);
    let num = |s: Option<&str>, what: &str| -> Result<Option<u8>, String> {
        match s {
            None | Some("") => Ok(None),
            Some(v) => v.parse().map(Some).map_err(|_| format!("{what} \"{v}\" is not a number")),
        }
    };
    let mode = num(it.next(), "the mode")?.ok_or("--kbd-light needs at least a mode")?;
    let want = g5::Light {
        mode,
        brightness: num(it.next(), "the brightness")?,
        speed: num(it.next(), "the speed")?,
        colour: num(it.next(), "the colour")?,
    };
    match it.next() {
        Some(x) => Err(format!("\"{x}\" is one value more than MODE,BRIGHTNESS,SPEED,COLOUR takes")),
        None => Ok(want),
    }
}

fn main() {
    let args = clap::Command::new(APP_NAME)
        .version(APP_VERSION)
        .about("Dragonize: unofficial configuration tool for the M801-RGB and other Redragon gaming mice and keyboards (see --list-models)")
        .arg(clap::Arg::new("screenshot").long("screenshot").value_name("FILE.PNG").help("Render a scene to a PNG and exit (no window)"))
        .arg(clap::Arg::new("scene").long("scene").value_name("NAME").default_value("main").help("Scene for --screenshot: main dpi light info led0..led7 btnmenu sub_basic firekey assignkey combokey macro macro1 macro_rec macro_long newmacro perm select select_many nodevice live; keyboards also: kcolor; keyboards: main light info kled0.. keymenu keymedia keyset assignkey"))
        .arg(clap::Arg::new("lang").long("lang").value_name("tc|sc|pt|en|ru").help("UI language (default: saved choice, then M801_LANG, then Traditional Chinese like the original)"))
        .arg(clap::Arg::new("bundled-fonts").long("bundled-fonts").action(clap::ArgAction::SetTrue).help("Ignore system Microsoft JhengHei and use the bundled fonts"))
        .arg(clap::Arg::new("device-dump").long("device-dump").action(clap::ArgAction::SetTrue).help("Print the configuration stored on the connected mouse and exit"))
        .arg(clap::Arg::new("device-load").long("device-load").value_names(["FILE.pfd", "PROFILE"]).num_args(2).help("Write a saved profile to on-device profile 1-5 (same path as Apply) and exit"))
        .arg(clap::Arg::new("device-roundtrip").long("device-roundtrip").action(clap::ArgAction::SetTrue).help("Check that reading the mouse into the app and encoding it back changes no byte (no write)"))
        .arg(clap::Arg::new("device-apply").long("device-apply").action(clap::ArgAction::SetTrue).help("Run the Apply button's device path (write, reconnect, reopen) with the saved profiles, after --scene if one is given, and exit"))
        .arg(clap::Arg::new("dongle-dump").long("dongle-dump").action(clap::ArgAction::SetTrue).help("Print the blocks a device on its 2.4 GHz dongle answers with (their layout is not decoded yet)"))
        .arg(clap::Arg::new("compx-probe").long("compx-probe").action(clap::ArgAction::SetTrue).help("Ask a CompX mouse the same harmless question several ways and print every reply raw (reads only, writes nothing)"))
        .arg(clap::Arg::new("kbd-dump").long("kbd-dump").action(clap::ArgAction::SetTrue).help("Print the blocks a CDevG5KB keyboard answers with on the cable, with the lighting decoded"))
        .arg(clap::Arg::new("kbd-undo").long("kbd-undo").action(clap::ArgAction::SetTrue).help("Put back the block --kbd-light last replaced, byte for byte, including the parts that are not decoded"))
        .arg(clap::Arg::new("kbd-light").long("kbd-light").value_name("MODE[,BRIGHTNESS[,SPEED[,COLOUR]]]").help("Set the lighting of a CDevG5KB keyboard: the mode, and that mode's own brightness, speed and colour (--kbd-dump lists them)"))
        .arg(clap::Arg::new("screen-image").long("screen-image").value_name("FILE").help("M998-ULT or a keyboard with a screen (K720/K725/K746/K761/K762/K768-PRO, K759): write an image or GIF as the screen's animation and exit"))
        .arg(clap::Arg::new("screen-delay").long("screen-delay").value_name("N").value_parser(clap::value_parser!(u16).range(1..)).help("With --screen-image: the delay between frames, the M998-ULT's \"All Frames Delay\" (1-255) or a keyboard's playback interval in ms (default 100 for both)"))
        .arg(clap::Arg::new("screen-mode").long("screen-mode").value_name("animation|system").value_parser(["animation", "system"]).help("M998-ULT: show the animation or the system information on the screen and exit"))
        .arg(clap::Arg::new("screen-clock").long("screen-clock").action(clap::ArgAction::SetTrue).help("M998-ULT or a keyboard with a screen: set the screen's clock (and a keyboard's volume) to this computer's and exit"))
        .arg(clap::Arg::new("watch-devices").long("watch-devices").action(clap::ArgAction::SetTrue).help("Print what the window would do each time a device is plugged or unplugged, and exit on Ctrl-C"))
        .arg(clap::Arg::new("report").long("report").action(clap::ArgAction::SetTrue).help("Everything a device report needs, in one output: the machine, every supported device, its blocks with what is decoded of them, and each block read twice"))
        .arg(clap::Arg::new("diagnose").long("diagnose").action(clap::ArgAction::SetTrue).help("Report why the mouse can or cannot be used on this machine"))
        .arg(clap::Arg::new("install-udev-rule").long("install-udev-rule").action(clap::ArgAction::SetTrue).help("Grant the logged-in user access to the mouse (asks for the admin password once)"))
        .arg(clap::Arg::new("no-device").long("no-device").action(clap::ArgAction::SetTrue).help("Do not talk to the mouse (edit saved profiles only)"))
        .arg(clap::Arg::new("config-dir").long("config-dir").value_name("DIR").help("Profile directory (default: ~/.config/m801-rgb)"))
        .arg(clap::Arg::new("model").long("model").value_name("KEY").help("Model to show without a mouse (screenshots, --no-device); see --list-models"))
        .arg(clap::Arg::new("usb").long("usb").value_name("PORT").help("With several mice plugged, the one on this USB port (as --diagnose prints it)"))
        .arg(clap::Arg::new("daemon").long("daemon").action(clap::ArgAction::SetTrue).help("Background mode: follow the mouse's profile button and apply each profile's pointer settings (started by the app and at login)"))
        .arg(clap::Arg::new("autostart").long("autostart").value_name("on|off").value_parser(["on", "off"]).help("Start the background mode at login (default on)"))
        .arg(clap::Arg::new("list-models").long("list-models").action(clap::ArgAction::SetTrue).help("List the supported models and exit"))
        .get_matches();

    if args.get_flag("list-models") {
        for m in models::MODELS {
            let rev = if m.bcd == (0, 0) { "any      ".to_string() } else { format!("{:04x}-{:04x}", m.bcd.0, m.bcd.1) };
            if let Some(kb) = m.kb {
                println!("{:<13} {:04x}:{:04x} rev {}  {:<22} keyboard, {} keys, {} lighting modes", m.key, m.vid, m.pid, rev, m.name, kb.keys.len(), kb.leds.len());
                continue;
            }
            println!("{:<13} {:04x}:{:04x} rev {}  {:<22} {} buttons, {}-{} CPI{}", m.key, m.vid, m.pid, rev, m.name,
                m.buttons.len(), m.dpi_min(), m.dpi_max(), if m.light_modes().is_none() && matches!(m.mouse_lights(), (None, None)) { ", lighting not supported" } else { "" });
        }
        return;
    }
    if let Some(k) = args.get_one::<String>("model") {
        match models::by_key(k) {
            Some(m) => models::set_current(m),
            None => {
                eprintln!("unknown model {k:?}; see --list-models");
                std::process::exit(1);
            }
        }
    }
    // CLI device commands: the chosen (or only) mouse, its model made current
    let open_cli = || -> std::io::Result<device::Device> {
        let d = device::Device::open_first(args.get_one::<String>("usb").map(|s| s.as_str()))?;
        models::set_current(d.found.model);
        Ok(d)
    };
    // the dump flags are about one device of a kind: with several plugged and no --usb given,
    // open the one the dump is for and not whichever came first (issue #2)
    let open_kind = |want: fn(&device::Found) -> bool| -> std::io::Result<device::Device> {
        let d = device::Device::open_where(args.get_one::<String>("usb").map(|s| s.as_str()), want)?;
        models::set_current(d.found.model);
        Ok(d)
    };

    // the keyboard, its command report, and the products its password names: which they are
    // decides both the modes it has and where each one keeps its settings, so neither the
    // writing flags nor the undo go ahead without them
    let open_g5 = || -> Result<(device::Device, Vec<&'static models::Model>), String> {
        // either transport: the cable's Led block and the dongle's Cfg block are the same bytes
        let d = open_kind(|f| f.g5().is_some() || f.dongle().is_some()).map_err(|e| e.to_string())?;
        if d.found.g5().is_none() && d.found.dongle().is_none() {
            return Err(format!("{} does not speak the CDevG5KB protocol", d.found.model.name));
        }
        let psd = g5::psd_any(&d).ok_or("the keyboard did not answer the password it is identified by")?;
        let models = models::identify_kbds(d.found.model.vid, d.found.model.pid, psd);
        match models.is_empty() {
            true => Err("no product of the registry answers this keyboard's password".into()),
            false => Ok((d, models)),
        }
    };

    if args.get_flag("daemon") {
        daemon::run();
        return;
    }
    if let Some(v) = args.get_one::<String>("autostart") {
        match daemon::set_autostart(v == "on") {
            Ok(()) => println!("background mode at login: {v}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("report") {
        print!("{}", report::report());
        return;
    }
    if args.get_flag("diagnose") {
        print!("{}", device::diagnose());
        println!("{}", daemon::status());
        return;
    }
    if args.get_flag("install-udev-rule") {
        match device::install_udev_rule() {
            Ok(()) => println!("access granted: {}", device::UDEV_PATH),
            Err(e) => {
                eprintln!("{e}\nmanual install:\n  sudo tee {} <<'EOF'\n{}EOF\n  sudo udevadm control --reload-rules && sudo udevadm trigger", device::UDEV_PATH, device::udev_rule());
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("kbd-dump") {
        match open_kind(|f| f.g5().is_some()) {
            Ok(d) => match d.found.g5() {
                Some(_) => print!("{}", g5::dump(&d)),
                None => {
                    eprintln!("{} does not speak the CDevG5KB protocol (--device-dump prints its settings)", d.found.model.name);
                    std::process::exit(1);
                }
            },
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("kbd-undo") {
        let (d, models) = match open_g5() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        let keep = g5::kept_block(models[0]);
        let block = match std::fs::read(&keep) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("nothing was written: no block kept at {} ({e})", keep.display());
                std::process::exit(1);
            }
        };
        // the keys too, when a write replaced them: undoing half of what was written would be
        // worse than not offering it
        let keys = g5::kept_keys(models[0]);
        if let Ok(k) = std::fs::read(&keys) {
            match g5::restore_keys(&d, &k) {
                Ok(n) if n == 0 => println!("the key table already matches {}", keys.display()),
                Ok(n) => println!("put back {n} keys from {}", keys.display()),
                Err(e) => {
                    eprintln!("the key table was not put back: {e}");
                    std::process::exit(1);
                }
            }
        }
        match g5::restore(&d, &block) {
            Ok((was, back)) => {
                let off: Vec<usize> = (0..block.len().min(back.len())).filter(|&i| block[i] != back[i]).collect();
                for (i, (a, b)) in was.iter().zip(&back).enumerate() {
                    if a != b {
                        println!("byte {i}: {a:02x} -> {b:02x}");
                    }
                }
                match off.is_empty() && block.len() == back.len() {
                    true => println!("put back {}, and every byte of it is what the keyboard now holds", keep.display()),
                    false => {
                        println!("the keyboard holds something else");
                        for i in off {
                            println!("  byte {i}: put back {:02x}, holds {:02x}", block[i], back[i]);
                        }
                    }
                }
                print!("{}", g5::light(&back, &g5::mode_names(&models)));
            }
            Err(e) => {
                eprintln!("nothing was written: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(spec) = args.get_one::<String>("kbd-light") {
        let want = match parse_light(spec) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        let (d, models) = match open_g5() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        match g5::set_light(&d, &models, &want) {
            Ok((was, now, back)) => {
                for (i, (a, b)) in was.iter().zip(&now).enumerate() {
                    if a != b {
                        println!("byte {i}: {a:02x} -> {b:02x}");
                    }
                }
                if was == now {
                    println!("the keyboard already had that; nothing moved");
                }
                // naming the bytes that did not take is the difference between knowing the
                // write landed and believing it
                let off: Vec<usize> = (0..now.len().min(back.len())).filter(|&i| now[i] != back[i]).collect();
                match (off.is_empty(), now.len() == back.len()) {
                    (true, true) => println!("read back: every byte of the block is what was written"),
                    _ => {
                        println!("read back: the keyboard holds something else");
                        for i in off {
                            println!("  byte {i}: wrote {:02x}, holds {:02x}", now[i], back[i]);
                        }
                    }
                }
                print!("{}", g5::light(&back, &g5::mode_names(&models)));
            }
            // a refusal and a keyboard that did not answer both end here, and neither changed
            // anything, so say that before the reason rather than leaving it to be guessed
            Err(e) => {
                eprintln!("nothing was written: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("compx-probe") {
        match open_cli() {
            Ok(d) => print!("{}", compx::probe(&d)),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    // the M998-ULT's screen (tft.rs): the steps run in the order the driver's buttons would
    let image = args.get_one::<String>("screen-image");
    let mode = args.get_one::<String>("screen-mode");
    if image.is_some() || mode.is_some() || args.get_flag("screen-clock") {
        let run = || -> Result<(), String> {
            let d = open_kind(|f| tft::find(f).is_some() || f.g5().is_some()).map_err(|e| e.to_string())?;
            if let Some(id) = d.found.g5().filter(|_| tft::find(&d.found).is_none()) {
                if mode.is_some() {
                    return Err("--screen-mode is the M998-ULT's; a keyboard's screen is switched from the keyboard".into());
                }
                let (w, h, max) = tft::g5_screen_at(&d).ok_or_else(|| format!("{} has no screen", d.found.model.name))?;
                if args.get_flag("screen-clock") {
                    tft::g5_clock(&d, id).map_err(|e| e.to_string())?;
                }
                if let Some(p) = image {
                    let frames = tft::g5_load(std::path::Path::new(p), w, h)?;
                    if frames.len() > max {
                        eprintln!("{} frames, the first {max} are written", frames.len());
                    }
                    let delay = args.get_one::<u16>("screen-delay").copied().unwrap_or(tft::G5_DELAY);
                    tft::g5_animation(&d, id, &frames, max, delay, |n, all| if n % 50 == 0 || n == all { eprint!("\r{}%", n * 100 / all) })
                        .map_err(|e| e.to_string())?;
                    eprintln!();
                }
                return Ok(());
            }
            let frames = image.map(|p| tft::load(std::path::Path::new(p))).transpose()?;
            let delay = match args.get_one::<u16>("screen-delay").copied() {
                Some(v) => u8::try_from(v).map_err(|_| "the M998-ULT's delay is 1-255".to_string())?,
                None => tft::DEFAULT_DELAY,
            };
            let f = tft::find(&d.found).ok_or_else(|| format!("{} has no screen (no 0xff06 interface)", d.found.model.name))?;
            let s = device::Device::open(&f).map_err(|e| format!("{}: {e}", f.hidraw.display()))?;
            let send = |r: &[[u8; 65]]| tft::send(&s, r, |_| ()).map_err(|e| format!("{}: {e}", f.hidraw.display()));
            if args.get_flag("screen-clock") {
                send(&[tft::clock(tft::now())])?;
            }
            if let Some(frames) = frames {
                if frames.len() > tft::MAX_FRAMES {
                    eprintln!("{} frames, the first {} are written", frames.len(), tft::MAX_FRAMES);
                }
                let r = tft::animation(&frames, delay);
                tft::send(&s, &r, |n| if n % 500 == 0 || n == r.len() { eprint!("\r{}%", n * 100 / r.len()) })
                    .map_err(|e| format!("{}: {e}", f.hidraw.display()))?;
                eprintln!();
            }
            if let Some(m) = mode {
                send(&[tft::mode(m == "system")])?;
            }
            Ok(())
        };
        if let Err(e) = run() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if args.get_flag("dongle-dump") {
        match open_kind(|f| f.dongle().is_some()) {
            Ok(d) => match d.found.dongle() {
                Some(kind) => print!("{}", dg::dump(&d, kind)),
                None => {
                    // a wireless-only mouse whose dongle answers another protocol was told it
                    // was on a cable, which it has none of (issue #9)
                    // for a Sinowealth mouse of the DEV_n builds this is not a guess: its
                    // package carries no dongle id of its own and its driver speaks the
                    // ordinary protocol straight through the dongle, so there is nothing for
                    // this flag to read and nothing wrong (issue #9, whose reporter was told
                    // his cableless mouse was on a cable)
                    let known = d.found.model.proto == models::Proto::CompxFeature;
                    eprintln!(
                        "{} does not answer the 2.4 GHz dongle protocol on {} (no 0xff02 \
                         interface carrying twenty-byte reports).{}",
                        d.found.model.name,
                        d.path.display(),
                        match known {
                            true => " That is how this product is built: its own Windows package                                      has no separate id for the dongle and drives the mouse                                      through it with the same protocol as a cable, so this flag                                      has nothing to read whichever way it is connected. Use                                      --device-dump, or --report for everything at once.",
                            false => " On a cable that is expected; on a dongle it means this one                                       speaks something else, and --device-dump is the flag to try.",
                        }
                    );
                    std::process::exit(1);
                }
            },
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("device-dump") {
        // a keyboard answers none of the reports the mouse path reads: it used to be sent down
        // it anyway and the dump died on the stall the keyboard answered with
        if let Ok(d) = open_cli() {
            if let Some(kb) = d.found.model.kb {
                match kbd::read_config(&d, kb) {
                    Ok(c) => print!("{}", kbd::dump(&d, kb, &c)),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                }
                return;
            }
        }
        match open_cli().and_then(|d| device::read_config(&d).map(|c| (d, c))) {
            Ok((d, c)) => {
                println!("{} ({}, rev {:04x})  device {}  active profile {}", d.found.model.name, d.found.model.key, d.found.bcd, d.path.display(), c.active + 1);
                let macros = device::macros_from_device(&c, &[]);
                for m in &macros {
                    let steps: Vec<String> = m.steps.iter().map(|s| match s.action {
                        model::Action::Down => format!("+{}", s.key),
                        model::Action::Up => format!("-{}", s.key),
                        model::Action::Delay => format!("{}ms", s.ms),
                    }).collect();
                    println!("macro slot {:>2}: {}", m.slot.unwrap_or(0) + 1, steps.join(" "));
                }
                for (i, p) in c.profiles.iter().enumerate() {
                    let mut pr = model::Profile::default();
                    device::apply_to_profile_with(p, &mut pr, &macros);
                    device::name_held_macros(&c, &mut pr);
                    device::apply_light10(&c, &mut pr);
                    let l = &pr.lights[pr.light_mode];
                    println!("profile {} lighting: mode {} color #{:06x} brightness {}", i + 1, pr.light_mode, l.color, l.brightness + 1);
                    println!("profile {}: stage {} polling {} Hz", i + 1, pr.dpi_stage + 1, model::POLLING_HZ_LIST[pr.polling]);
                    for s in 0..5 {
                        println!("  DPI{} {:>5} {}", s + 1, pr.dpi[s], if pr.dpi_enabled[s] { "on" } else { "off" });
                    }
                    for (b, raw) in p.buttons.iter().enumerate() {
                        let f = device::decode_func(*raw).map(|f| format!("{f:?}")).unwrap_or_else(|| "(raw)".into());
                        println!("  button {:>2}: {:02x} {:02x} {:02x} {:02x}  {f}", b + 1, raw[0], raw[1], raw[2], raw[3]);
                    }
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.get_flag("device-roundtrip") {
        let r = (|| -> Result<usize, String> {
            let d = open_cli().map_err(|e| e.to_string())?;
            let cur = device::read_config(&d).map_err(|e| e.to_string())?;
            let mut macros = device::macros_from_device(&cur, &[]);
            let mut profiles = vec![model::Profile::default(); 5];
            for (i, p) in cur.profiles.iter().enumerate() {
                device::apply_to_profile_with(p, &mut profiles[i], &macros);
                device::name_held_macros(&cur, &mut profiles[i]);
                device::apply_light10(&cur, &mut profiles[i]);
            }
            let new = device::DeviceConfig {
                active: cur.active,
                macros: device::macros_to_device(&mut macros, &cur.macros),
                profiles: (0..5).map(|i| device::profile_to_device_with(&profiles[i], &cur.profiles[i], &macros)).collect(),
                blocks: device::macro_blocks(&profiles, &macros),
            };
            let mut diffs = 0;
            for (i, (a, b)) in cur.profiles.iter().zip(&new.profiles).enumerate() {
                if a != b {
                    diffs += 1;
                    println!("profile {}:\n  device {:?}\n  app    {:?}", i + 1, a, b);
                }
            }
            for (s, (a, b)) in cur.macros.iter().zip(&new.macros).enumerate() {
                if a != b {
                    diffs += 1;
                    println!("macro slot {} differs", s + 1);
                }
            }
            Ok(diffs)
        })();
        match r {
            Ok(0) => println!("round trip identical: Apply without changes writes nothing"),
            Ok(n) => {
                println!("{n} blocks differ");
                std::process::exit(2);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(mut v) = args.get_many::<String>("device-load") {
        let (file, n) = (v.next().unwrap(), v.next().unwrap().parse::<usize>().unwrap_or(1).clamp(1, 5) - 1);
        let r = (|| -> Result<(), String> {
            let d = open_cli().map_err(|e| e.to_string())?;
            let pr = model::Profile::load(std::path::Path::new(file)).ok_or("cannot read profile file")?;
            let cur = device::read_config(&d).map_err(|e| e.to_string())?;
            let mut new = cur.clone();
            let mut macros = device::macros_from_device(&cur, &[]);
            new.macros = device::macros_to_device(&mut macros, &cur.macros);
            new.profiles[n] = device::profile_to_device_with(&pr, &cur.profiles[n], &macros);
            new.blocks = if n == 0 { device::macro_blocks(std::slice::from_ref(&pr), &macros) } else { Vec::new() };
            device::write_config(&d, &new, &cur).map_err(|e| e.to_string())?;
            println!("profile {} written and verified by read-back", n + 1);
            if new.profiles[n].polling_ms != cur.profiles[n].polling_ms {
                let found = d.found.clone();
                drop(d);
                device::usb_reset(&found).map_err(|e| format!("polling needs a reconnect: {e}"))?;
                println!("mouse re-enumerated to apply the polling rate");
            }
            Ok(())
        })();
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let lang = initial_lang(args.get_one::<String>("lang"));
    let fonts = load_fonts(args.get_flag("bundled-fonts"));
    let res = Res::new(fonts, lang);
    let dir = args.get_one::<String>("config-dir").map(PathBuf::from).unwrap_or_else(model::config_dir);

    if args.get_flag("watch-devices") {
        // the window's own hotplug step, once a second, saying what it decided: the way to see
        // unplugging and replugging without a window to watch
        let mut state = State::new(dir, lang);
        if let Some(u) = args.get_one::<String>("usb") {
            state.aim(u);
        }
        state.attach_device();
        state.enable_hotplug();
        println!("{}", state.devices_line());
        let start = std::time::Instant::now();
        let mut was = String::new();
        loop {
            state.poll_hotplug_now();
            let now = state.devices_line();
            if now != was {
                use std::io::Write;
                println!("{:7.1}s  {now}", start.elapsed().as_secs_f32());
                let _ = std::io::stdout().flush();
                was = now;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    }

    if let Some(out) = args.get_one::<String>("screenshot") {
        // scenes start from factory defaults so they compare against the original's captures
        let tmp = std::env::temp_dir().join(format!("m801-scene-{}", std::process::id()));
        let scene = args.get_one::<String>("scene").unwrap();
        // the live scenes render whatever is plugged in, so they use the real profiles and the
        // model chosen for that port; the rest start from factory defaults, to compare against
        // the original's captures
        let live = scene.starts_with("live");
        let mut state = State::new(if live { dir.clone() } else { tmp.clone() }, lang);
        if let Some(u) = args.get_one::<String>("usb") {
            state.aim(u);
        }
        state.scene(scene, &res.strs);
        let mut canvas = Canvas::new(WIN_W, WIN_H);
        let inp = Input { mouse: (-1, -1), ..Default::default() };
        state.frame(&res, &mut canvas, inp);
        let img = image::RgbaImage::from_raw(WIN_W as u32, WIN_H as u32, canvas.to_rgba_bytes()).unwrap();
        img.save(out).expect("write screenshot");
        let _ = std::fs::remove_dir_all(tmp);
        return;
    }

    if args.get_flag("device-apply") {
        let d = open_cli().map_err(|e| e.to_string());
        let mut state = State::new(dir, lang);
        if let Ok(d) = d {
            state.choose(&d.found);
        }
        state.attach_device();
        // --scene edits what was just read, so an Apply can be driven from the command line
        // the way the window drives it (the device write paths are checked that way)
        let scene = args.get_one::<String>("scene").unwrap();
        if scene != "main" {
            state.scene(scene, &res.strs);
        }
        match state.apply_to_device() {
            Ok(()) => println!("applied, reconnected and reopened: {}", state.device_path().unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let mut state = State::new(dir, lang);
    if !args.get_flag("no-device") {
        if let Some(f) = device::scan().iter().find(|f| Some(&f.usb_name()) == args.get_one::<String>("usb")) {
            state.choose(f);
        }
        state.enable_hotplug();
        state.attach_device();
        daemon::sync_autostart();
        daemon::ensure_running();
    }
    // one canvas pixel per physical pixel, or an integer multiple on HiDPI
    let icon = image::load_from_memory(include_bytes!("../assets/brand/icon.png")).ok().map(|i| {
        let i = i.to_rgba8();
        let (w, h) = i.dimensions();
        std::sync::Arc::new(egui::IconData { rgba: i.into_raw(), width: w, height: h })
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([WIN_W as f32, WIN_H as f32])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_title("DRAGONIZE GAMING MOUSE")
        .with_app_id("dragonize");
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let r = eframe::run_native(
        "DRAGONIZE GAMING MOUSE",
        options,
        Box::new(move |cc| {
            let ppp = cc.egui_ctx.native_pixels_per_point().unwrap_or(1.0);
            let scale = ppp.round().max(1.0);
            // logical size such that the canvas maps to `scale` physical pixels per pixel
            cc.egui_ctx.set_pixels_per_point(ppp);
            let logical = scale / ppp;
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(WIN_W as f32 * logical, WIN_H as f32 * logical)));
            Ok(Box::new(App { res, state, canvas: Canvas::new(WIN_W, WIN_H), tex: None, last_click: None, scale: logical, mods: [false; 4] }))
        }),
    );
    if let Err(e) = r {
        eprintln!("{APP_NAME}: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_keys_become_key_events() {
        // Ctrl down, C down / up, Ctrl up, then Super alone: what a macro records
        let mut held = [false; 4];
        let mut out = Vec::new();
        mod_events(&mut held, [true, false, false, false], &mut out);
        mod_events(&mut held, [true, false, false, false], &mut out);
        mod_events(&mut held, [false, false, false, true], &mut out);
        let got: Vec<(&str, bool)> = out.iter().map(|k| (k.name.as_str(), k.pressed)).collect();
        assert_eq!(got, [("Ctrl", true), ("Ctrl", false), ("Win", true)]);
        for n in MOD_KEYS {
            assert!(device::key_usage(n).is_some(), "{n}");
        }
    }
}
