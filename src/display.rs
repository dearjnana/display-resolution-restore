use std::{
    mem::{size_of, size_of_val, zeroed},
    ptr::{null, null_mut},
    thread,
    time::Duration,
};
use windows_sys::Win32::{Devices::Display::*, Graphics::Gdi::*};
pub type Size = (u32, u32);
pub fn label((w, h): Size) -> String {
    format!("{w} × {h}")
}
fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|x| *x == 0).unwrap_or(s.len())])
}
#[derive(Clone)]
pub struct Config {
    paths: Vec<DISPLAYCONFIG_PATH_INFO>,
    modes: Vec<DISPLAYCONFIG_MODE_INFO>,
}
fn status(n: impl Into<i64>) -> Result<(), String> {
    let n = n.into();
    if n == 0 {
        Ok(())
    } else {
        Err(format!("Windows 显示配置错误 {n}"))
    }
}
impl Config {
    pub fn read() -> Result<Self, String> {
        unsafe {
            for _ in 0..4 {
                let (mut p, mut m) = (0, 0);
                status(GetDisplayConfigBufferSizes(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut p,
                    &mut m,
                ))?;
                let mut paths = vec![zeroed(); p as usize];
                let mut modes = vec![zeroed(); m as usize];
                let n = QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut p,
                    paths.as_mut_ptr(),
                    &mut m,
                    modes.as_mut_ptr(),
                    null_mut(),
                );
                if n == 122 {
                    continue;
                }
                status(n)?;
                paths.truncate(p as usize);
                modes.truncate(m as usize);
                return Ok(Self { paths, modes });
            }
            Err("显示器连接正在变化，请刷新。".into())
        }
    }
    fn apply(&self, flags: u32) -> Result<(), String> {
        unsafe {
            status(SetDisplayConfig(
                self.paths.len() as _,
                self.paths.as_ptr(),
                self.modes.len() as _,
                self.modes.as_ptr(),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG | flags,
            ))
        }
    }
    fn index(&self, path: &DISPLAYCONFIG_PATH_INFO) -> Result<usize, String> {
        let i = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
        if self.modes.get(i).map(|m| m.infoType) != Some(DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE) {
            return Err("无法读取桌面显示模式。".into());
        }
        Ok(i)
    }
    pub fn screens(&self) -> Result<Vec<Screen>, String> {
        unsafe {
            let mut out: Vec<Screen> = vec![];
            for path in &self.paths {
                let i = self.index(path)?;
                let s = self.modes[i].Anonymous.sourceMode;
                let t = path.targetInfo;
                let mut name: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
                name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of_val(&name) as _,
                    adapterId: t.adapterId,
                    id: t.id,
                };
                let named = DisplayConfigGetDeviceInfo(&mut name.header) == 0;
                let id = format!("{}:{}:{}", t.adapterId.HighPart, t.adapterId.LowPart, t.id);
                let monitor = if named {
                    string(&name.monitorFriendlyDeviceName)
                } else {
                    String::new()
                };
                let preferred =
                    preferred_mode(&t).map(|pref| oriented((pref.width, pref.height), t.rotation));
                let signal = self
                    .modes
                    .get(t.Anonymous.modeInfoIdx as usize)
                    .filter(|mode| mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET)
                    .map(|mode| mode.Anonymous.targetMode.targetVideoSignalInfo.activeSize)
                    .filter(|size| size.cx > 0 && size.cy > 0)
                    .map(|size| oriented((size.cx, size.cy), t.rotation));
                if let Some(old) = out.iter_mut().find(|x| x.index == i) {
                    // A clone group has one desktop but may have several output timings.
                    old.signal = None;
                    old.key.push_str(&format!("|{id}"));
                    old.title.push_str(&format!(
                        " + {}",
                        if monitor.is_empty() {
                            "复制屏"
                        } else {
                            &monitor
                        }
                    ));
                    if old.preferred != preferred {
                        old.preferred = None
                    }
                    continue;
                }
                let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = zeroed();
                source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of_val(&source) as _,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                };
                status(DisplayConfigGetDeviceInfo(&mut source.header))?;
                let mut modes = vec![(s.width, s.height)];
                let mut dm: DEVMODEW = zeroed();
                dm.dmSize = size_of::<DEVMODEW>() as _;
                let device = source.viewGdiDeviceName.as_ptr();
                let mut current: DEVMODEW = dm;
                EnumDisplaySettingsW(device, ENUM_CURRENT_SETTINGS, &mut current);
                for k in 0.. {
                    if EnumDisplaySettingsW(device, k, &mut dm) == 0 {
                        break;
                    }
                    let size = (dm.dmPelsWidth, dm.dmPelsHeight);
                    if dm.Anonymous1.Anonymous2.dmDisplayOrientation
                        == current.Anonymous1.Anonymous2.dmDisplayOrientation
                        && !modes.contains(&size)
                    {
                        modes.push(size)
                    }
                }
                modes.sort_unstable_by(|a, b| b.cmp(a));
                let title = if monitor.is_empty() {
                    string(&source.viewGdiDeviceName)
                } else {
                    monitor
                };
                out.push(Screen {
                    index: i,
                    title,
                    key: id,
                    current: (s.width, s.height),
                    preferred,
                    signal,
                    modes,
                    target: (s.width, s.height),
                    selected: false,
                });
            }
            let single = self.paths.len() == 1;
            for screen in &mut out {
                screen.select_default(single);
            }
            Ok(out)
        }
    }

    pub fn trial(&self, rows: &[Screen]) -> Result<Method, String> {
        let fresh = self.screens()?;
        check_rows(rows, &fresh, false)?;
        let changes: Vec<_> = rows.iter().filter(|row| row.changing()).collect();
        if changes.is_empty() {
            return Err("请选择需要调整的屏幕和分辨率。".into());
        }
        // For a single active display, ask the driver for timings matching the
        // requested width and height. The saved desktop can already be correct.
        if self.paths.len() == 1 && changes[0].current != changes[0].target {
            let goal = changes[0].target;
            match change_single(goal, 0) {
                Ok(()) => return Ok(Method::Single(goal)),
                Err(reason) => self
                    .apply_layout(&changes, &fresh)
                    .map_err(|e| format!("{reason}，备用切换失败 · {e}"))?,
            }
        } else {
            self.apply_layout(&changes, &fresh)?;
        }
        Ok(Method::Layout)
    }

    fn apply_layout(&self, changes: &[&Screen], fresh: &[Screen]) -> Result<(), String> {
        let mut next = self.clone();
        for row in changes {
            let active = fresh.iter().find(|f| f.key == row.key).ok_or(CHANGED)?;
            let mode = unsafe { &mut next.modes[active.index].Anonymous.sourceMode };
            (mode.width, mode.height) = row.target;
            for path in &mut next.paths {
                if unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize != active.index {
                    continue;
                }
                // Reuse a known native timing when available. Otherwise let
                // Windows choose one without pinning the previous refresh rate.
                let target = &mut path.targetInfo;
                if let Some(pref) = preferred_mode(target)
                    .filter(|p| oriented((p.width, p.height), target.rotation) == row.target)
                {
                    let slot = unsafe { target.Anonymous.modeInfoIdx } as usize;
                    if let Some(entry) = next
                        .modes
                        .get_mut(slot)
                        .filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET)
                    {
                        entry.Anonymous.targetMode = pref.targetMode;
                        target.refreshRate = pref.targetMode.targetVideoSignalInfo.vSyncFreq;
                        target.scanLineOrdering =
                            pref.targetMode.targetVideoSignalInfo.scanLineOrdering;
                        continue;
                    }
                }
                target.Anonymous.modeInfoIdx = u32::MAX;
                target.refreshRate = DISPLAYCONFIG_RATIONAL {
                    Numerator: 0,
                    Denominator: 0,
                };
                target.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING_UNSPECIFIED;
            }
        }
        next.apply(SDC_VALIDATE | SDC_ALLOW_CHANGES)?;
        next.apply(SDC_APPLY | SDC_ALLOW_CHANGES)
    }

    fn verified(rows: &[Screen], preview: bool) -> Result<Self, String> {
        // A display driver may report the previous mode for several frames.
        let read_back = || {
            let config = Self::read()?;
            check_rows(rows, &config.screens()?, preview)?;
            Ok(config)
        };
        for _ in 0..5 {
            if let Ok(config) = read_back() {
                return Ok(config);
            }
            thread::sleep(Duration::from_millis(120));
        }
        read_back()
    }

    pub fn restore(&self, rows: &[Screen]) -> Result<(), String> {
        let current = Self::read()?.screens()?;
        if !same_displays(rows, &current) {
            return Err(CHANGED.into());
        }
        if let Err(error) = self.apply(SDC_APPLY) {
            if self.paths.len() != 1 {
                return Err(error);
            }
            change_single(rows[0].current, 0)?;
        }
        Self::verified(rows, false).map(|_| ())
    }
}

const CHANGED: &str = "显示器连接或模式已改变，请刷新后重试。";

fn oriented((width, height): Size, rotation: DISPLAYCONFIG_ROTATION) -> Size {
    match rotation {
        DISPLAYCONFIG_ROTATION_ROTATE90 | DISPLAYCONFIG_ROTATION_ROTATE270 => (height, width),
        _ => (width, height),
    }
}

fn preferred_mode(
    target: &DISPLAYCONFIG_PATH_TARGET_INFO,
) -> Option<DISPLAYCONFIG_TARGET_PREFERRED_MODE> {
    let mut pref: DISPLAYCONFIG_TARGET_PREFERRED_MODE = unsafe { zeroed() };
    pref.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE,
        size: size_of_val(&pref) as _,
        adapterId: target.adapterId,
        id: target.id,
    };
    let code = unsafe { DisplayConfigGetDeviceInfo(&mut pref.header) };
    (code == 0 && pref.width > 0 && pref.height > 0).then_some(pref)
}

fn change_single((width, height): Size, flags: CDS_TYPE) -> Result<(), String> {
    let mut mode: DEVMODEW = unsafe { zeroed() };
    mode.dmSize = size_of::<DEVMODEW>() as _;
    if unsafe { EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut mode) } == 0 {
        return Err("无法读取主屏幕显示模式".into());
    }
    mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
    mode.dmPelsWidth = width;
    mode.dmPelsHeight = height;
    for action in [CDS_TEST, flags] {
        let code = unsafe { ChangeDisplaySettingsExW(null(), &mode, null_mut(), action, null()) };
        if code != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("驱动未接受 {width} × {height}（返回码 {code}）"));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Method {
    Single(Size),
    Layout,
}
impl Method {
    pub fn verify_trial(&mut self, rows: &[Screen]) -> Result<(), String> {
        if let Err(error) = Config::verified(rows, true) {
            // A successful driver call can leave the old signal active. Retry
            // once with an explicit target timing on the same physical display.
            if !matches!(self, Self::Single(_)) {
                return Err(error);
            }
            let current = Config::read()?;
            let fresh = current.screens()?;
            if current.paths.len() != 1 || !same_displays(rows, &fresh) {
                return Err(CHANGED.into());
            }
            current
                .apply_layout(&[&rows[0]], &fresh)
                .map_err(|e| format!("{error}，备用切换失败 · {e}"))?;
            *self = Self::Layout;
            Config::verified(rows, true)?;
        }
        Ok(())
    }

    pub fn save(self, rows: &[Screen]) -> Result<(), String> {
        let actual = Config::verified(rows, true)?;
        match self {
            Self::Single(goal) => change_single(goal, CDS_UPDATEREGISTRY)?,
            Self::Layout => actual.apply(SDC_APPLY | SDC_SAVE_TO_DATABASE)?,
        }
        Config::verified(rows, true).map(|_| ())
    }
}

fn same_displays(rows: &[Screen], actual: &[Screen]) -> bool {
    rows.len() == actual.len()
        && rows
            .iter()
            .all(|row| actual.iter().any(|a| a.key == row.key))
}

fn check_rows(rows: &[Screen], actual: &[Screen], preview: bool) -> Result<(), String> {
    if rows.len() != actual.len() {
        return Err(CHANGED.into());
    }
    for row in rows {
        let observed = actual.iter().find(|a| a.key == row.key).ok_or(CHANGED)?;
        let changing = preview && row.changing();
        let expected = if changing { row.target } else { row.current };
        if observed.current != expected {
            return Err(format!(
                "{} 桌面应为 {}，实际为 {}",
                row.title,
                label(expected),
                label(observed.current)
            ));
        }
        // Scaling is legitimate for custom sizes. A native recovery must also
        // reach the panel, not just change the logical desktop dimensions.
        let signal = if !changing {
            row.signal
        } else {
            row.preferred.filter(|&size| size == expected)
        };
        if signal.is_some() && row.signal.is_some() && observed.signal.is_none() {
            return Err(format!("{} 暂时无法确认输出信号", row.title));
        }
        if let (Some(want), Some(got)) = (signal, observed.signal) {
            if want != got {
                return Err(format!(
                    "{} 输出信号应为 {}，实际为 {}",
                    row.title,
                    label(want),
                    label(got)
                ));
            }
        }
    }
    Ok(())
}

pub struct Screen {
    index: usize,
    pub title: String,
    pub key: String,
    pub current: Size,
    pub preferred: Option<Size>,
    pub signal: Option<Size>,
    pub modes: Vec<Size>,
    pub target: Size,
    pub selected: bool,
}
impl Screen {
    fn select_default(&mut self, single: bool) {
        self.target = self
            .preferred
            .filter(|p| self.modes.contains(p))
            .unwrap_or(self.current);
        self.selected = single && self.needs_adjustment();
    }

    fn needs_adjustment(&self) -> bool {
        self.target != self.current
            || (self.preferred == Some(self.target)
                && self.signal.is_some_and(|v| v != self.target))
    }

    pub fn changing(&self) -> bool {
        self.selected && self.needs_adjustment()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NATIVE: Size = (3440, 1440);
    const UHD: Size = (3840, 2160);

    fn display(key: &str, current: Size, signal: Size) -> Screen {
        Screen {
            index: 0,
            key: key.into(),
            title: key.into(),
            current,
            preferred: Some(NATIVE),
            signal: Some(signal),
            modes: vec![UHD, NATIVE, (1920, 1080)],
            target: current,
            selected: false,
        }
    }

    #[test]
    fn single_screen_offers_native_recovery_only_when_needed() {
        let mut screen = display("single", UHD, UHD);
        screen.select_default(true);
        assert!(screen.changing());
        assert_eq!(screen.target, NATIVE);
        screen.current = NATIVE;
        screen.select_default(true);
        assert!(screen.changing());
        screen.signal = Some(NATIVE);
        screen.select_default(true);
        assert!(!screen.selected);
    }

    #[test]
    fn a_stale_signal_cannot_pass_native_verification() {
        let mut goal = display("wide", UHD, UHD);
        goal.select_default(true);
        let rows = [goal];
        assert!(check_rows(&rows, &[display("wide", NATIVE, UHD)], true).is_err());
        assert!(check_rows(&rows, &[display("wide", NATIVE, NATIVE)], true).is_ok());
        assert!(check_rows(&rows, &[display("wide", UHD, UHD)], false).is_ok());
        assert!(check_rows(&rows, &[display("new", NATIVE, NATIVE)], true).is_err());
    }

    #[test]
    fn verify_only_requested_changes_and_allow_driver_scaling_for_custom_modes() {
        let mut first = display("A", UHD, UHD);
        let mut second = display("B", UHD, UHD);
        first.select_default(false);
        second.select_default(false);
        assert!(!first.selected && !second.selected);
        first.target = (1920, 1080);
        first.selected = true;
        let mut goals = [first, second];
        let mut actual = [display("B", UHD, UHD), display("A", (1920, 1080), NATIVE)];
        assert!(check_rows(&goals, &actual, true).is_ok());
        actual[0] = display("B", NATIVE, NATIVE);
        assert!(check_rows(&goals, &actual, true).is_err());
        goals[1].selected = true;
        assert!(check_rows(&goals, &actual, true).is_ok());
    }

    #[test]
    fn unavailable_preferred_mode_requires_manual_choice() {
        let mut screen = display("single", UHD, UHD);
        screen.modes = vec![UHD];
        screen.select_default(true);
        assert!(!screen.selected);
        assert_eq!(screen.target, UHD);
        screen.preferred = None;
        screen.select_default(true);
        assert!(!screen.changing());
    }

    #[test]
    fn portrait_uses_the_same_orientation_for_signal_and_desktop() {
        for rotation in [
            DISPLAYCONFIG_ROTATION_ROTATE90,
            DISPLAYCONFIG_ROTATION_ROTATE270,
        ] {
            assert_eq!(oriented(NATIVE, rotation), (1440, 3440));
        }
        assert_eq!(oriented(NATIVE, DISPLAYCONFIG_ROTATION_ROTATE180), NATIVE);
    }
}
