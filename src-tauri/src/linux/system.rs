//! Battery, network, radios, trash and power.

use super::{home, run, spawn, system_bus, Fault};
use crate::emit;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Mutex;
use std::time::Duration;
use zbus::blocking::Proxy;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    pub battery: Option<Battery>,
    pub network: Option<Network>,
    pub trash: i64,
    pub awake: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
    /// Minutes, when there's enough to go on.
    pub remaining: Option<u32>,
    pub saver: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Network {
    pub name: String,
    pub wifi: bool,
    /// 0 to 5.
    pub bars: Option<u8>,
}

static NOW: Mutex<Option<Status>> = Mutex::new(None);
static AWAKE: AtomicBool = AtomicBool::new(false);

pub fn now() -> Status {
    NOW.lock().unwrap().clone().unwrap_or_else(read)
}

fn read() -> Status {
    Status { battery: battery(), network: network(), trash: trash(), awake: AWAKE.load(SeqCst) }
}

fn word(p: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|t| t.trim().to_string())
}

fn battery() -> Option<Battery> {
    let supplies: Vec<_> = std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().map(|e| e.path()).collect();
    let is = |p: &Path, kind: &str| word(p.join("type")).as_deref() == Some(kind);
    // Mice and headsets report batteries here too. Theirs say "Device".
    let b = supplies.iter().find(|p| is(p, "Battery") && word(p.join("scope")).as_deref() != Some("Device"))?;
    let number = |n: &str| word(b.join(n)).and_then(|t| t.parse::<f64>().ok());
    let status = word(b.join("status")).unwrap_or_default();
    let mains = supplies.iter().any(|p| !is(p, "Battery") && word(p.join("online")).as_deref() == Some("1"));
    let left = number("energy_now").zip(number("power_now")).or_else(|| number("charge_now").zip(number("current_now")));
    let remaining = left.filter(|(_, rate)| *rate > 0.0 && status == "Discharging").map(|(have, rate)| (have / rate * 60.0) as u32);
    Some(Battery {
        percent: number("capacity")?.clamp(0.0, 100.0) as u8,
        charging: status == "Charging",
        plugged: mains || matches!(status.as_str(), "Charging" | "Full" | "Not charging"),
        remaining,
        saver: false,
    })
}

/// Splits a line of nmcli's terse output. It escapes colons inside values.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.last_mut().unwrap().extend(chars.next()),
            ':' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

fn network() -> Option<Network> {
    let all = run("nmcli", &["-t", "-f", "TYPE,NAME", "connection", "show", "--active"]).ok()?;
    let found: Vec<_> = all.lines().map(fields).filter(|f| f.len() == 2).collect();
    let of = |kind: &str| found.iter().find(|f| f[0].contains(kind)).map(|f| f[1].clone());
    if let Some(name) = of("ethernet") {
        return Some(Network { name, wifi: false, bars: None });
    }
    of("wireless").map(|name| Network { name, wifi: true, bars: None })
}

fn trash_dir() -> std::path::PathBuf {
    super::data_dir().unwrap_or_else(home).join("Trash/files")
}

fn trash() -> i64 {
    std::fs::read_dir(trash_dir()).map_or(0, |d| d.count() as i64)
}

pub fn empty_trash() -> Result<(), String> {
    run("gio", &["trash", "--empty"])?;
    poll();
    Ok(())
}

pub fn poll() {
    let status = read();
    let mut now = NOW.lock().unwrap();
    if now.as_ref() != Some(&status) {
        *now = Some(status.clone());
        drop(now);
        emit("system", status);
    }
}

pub fn start() {
    std::thread::spawn(|| loop {
        poll();
        std::thread::sleep(Duration::from_secs(4));
    });
}

#[derive(Serialize)]
pub struct Radios {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

fn bluetooth() -> Result<Proxy<'static>, Fault> {
    Ok(Proxy::new(system_bus()?, "org.bluez", "/org/bluez/hci0", "org.bluez.Adapter1")?)
}

pub fn radios() -> Radios {
    let has_wifi = run("nmcli", &["-t", "-f", "TYPE", "device"]).is_ok_and(|t| t.lines().any(|l| l == "wifi"));
    let wifi = has_wifi.then(|| run("nmcli", &["radio", "wifi"]).is_ok_and(|t| t.trim() == "enabled"));
    let adapter = Path::new("/sys/class/bluetooth/hci0").exists();
    Radios { wifi, bluetooth: adapter.then(|| bluetooth().is_ok_and(|b| b.get_property("Powered").unwrap_or(false))) }
}

pub fn set_radio(wifi: bool, on: bool) -> Result<(), Fault> {
    if wifi {
        let _ = run("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]);
    } else {
        if on {
            let _ = run("rfkill", &["unblock", "bluetooth"]);
        }
        bluetooth()?.set_property("Powered", on).map_err(zbus::Error::from)?;
    }
    poll();
    Ok(())
}

#[derive(Serialize)]
pub struct Wifi {
    pub name: String,
    /// 0 to 100.
    pub strength: u8,
    pub locked: bool,
    pub joined: bool,
}

/// Networks in range, strongest first, each name once.
pub fn wifi_list() -> Vec<Wifi> {
    let said = run("nmcli", &["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list"]).unwrap_or_default();
    parse_wifi(&said)
}

fn parse_wifi(said: &str) -> Vec<Wifi> {
    let mut all: Vec<Wifi> = said
        .lines()
        .map(fields)
        .filter(|f| f.len() == 4 && !f[3].is_empty())
        .map(|f| Wifi { name: f[3].clone(), strength: f[1].parse().unwrap_or(0), locked: !f[2].is_empty() && f[2] != "--", joined: f[0] == "*" })
        .collect();
    all.sort_by_key(|w| (!w.joined, std::cmp::Reverse(w.strength)));
    let mut seen = std::collections::HashSet::new();
    all.retain(|w| seen.insert(w.name.clone()));
    all
}

/// Joins a network. With no password, tries what's remembered from last time.
pub fn wifi_join(name: &str, password: Option<&str>) -> Result<(), String> {
    let known = run("nmcli", &["-t", "-f", "NAME", "connection", "show"]).is_ok_and(|t| t.lines().any(|l| fields(l)[0] == name));
    let done = match password {
        Some(p) => run("nmcli", &["--wait", "25", "device", "wifi", "connect", name, "password", p]),
        None if known => run("nmcli", &["--wait", "25", "connection", "up", "id", name]),
        None => run("nmcli", &["--wait", "25", "device", "wifi", "connect", name]),
    };
    poll();
    done.map(drop).map_err(|e| {
        // A failed attempt leaves its wrong password behind.
        if password.is_some() {
            let _ = run("nmcli", &["connection", "delete", "id", name]);
        }
        let e = e.to_lowercase();
        if e.contains("secrets") || e.contains("password") || e.contains("802-11-wireless-security") {
            "That password didn’t work".into()
        } else {
            format!("Couldn’t join {name}")
        }
    })
}

/// Stops the screen going dark by itself.
pub fn keep_awake(on: bool) {
    AWAKE.store(on, SeqCst);
    let _ = run("xset", if on { &["s", "off", "-dpms"] } else { &["s", "on", "+dpms"] });
    poll();
}

pub fn power(action: &str) -> Result<(), String> {
    match action {
        "sleep" => run("systemctl", &["suspend"]).map(drop),
        "restart" => run("systemctl", &["reboot"]).map(drop),
        "shutdown" => run("systemctl", &["poweroff"]).map(drop),
        // There's no password on this system, so all a lock could do is go dark.
        "lock" => spawn("xset", &["dpms", "force", "off"]),
        "logout" => {
            crate::app().exit(0);
            Ok(())
        }
        _ => Err(format!("Unknown power action {action}")),
    }
}

pub fn hour() -> u32 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        t.tm_hour as u32
    }
}

#[derive(Serialize)]
pub struct About {
    pub version: String,
    pub name: String,
    pub chip: String,
    pub memory: u64,
    pub windows: String,
}

pub fn about() -> About {
    let find = |file: &str, key: &str, split: char| {
        let text = word(file).unwrap_or_default();
        text.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_once(split)).map(|(_, v)| v.trim().trim_matches('"').to_string()).unwrap_or_default()
    };
    let maker = word("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    let model = word("/sys/class/dmi/id/product_name").unwrap_or_default();
    let kb: f64 = find("/proc/meminfo", "MemTotal", ':').trim_end_matches(" kB").parse().unwrap_or(0.0);
    About {
        version: crate::app().package_info().version.to_string(),
        name: format!("{maker} {model}").trim().to_string(),
        chip: find("/proc/cpuinfo", "model name", ':'),
        memory: (kb / 1024.0 / 1024.0).round() as u64,
        windows: find("/etc/os-release", "PRETTY_NAME", '='),
    }
}

/// Here Orchard is the desktop, so it always opens at sign-in.
pub fn set_launch_at_login(_: bool) -> Result<(), String> {
    Ok(())
}

pub fn beep() {
    let _ = spawn("paplay", &["/usr/share/sounds/freedesktop/stereo/complete.oga"]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_nmcli_lines_around_escaped_colons() {
        assert_eq!(fields(r"a:b\:c:d\\e"), ["a", "b:c", r"d\e"]);
        assert_eq!(fields(""), [""]);
    }

    #[test]
    fn lists_each_network_once_with_the_joined_one_first() {
        let all = parse_wifi(" :90:WPA2:Cafe\n:95::Open\\: Air\n*:40:WPA2:Home\n:30:WPA2:Cafe\n:70:WPA2:\n");
        let names: Vec<_> = all.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Home", "Open: Air", "Cafe"]);
        assert!(all[0].joined && all[2].locked && !all[1].locked);
        assert_eq!(all[2].strength, 90);
    }
}
