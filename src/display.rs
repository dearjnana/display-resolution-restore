use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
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
    pub fn apply(&self, flags: u32) -> Result<(), String> {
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
                let mut pref: DISPLAYCONFIG_TARGET_PREFERRED_MODE = zeroed();
                pref.header = name.header;
                pref.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE;
                pref.header.size = size_of_val(&pref) as _;
                let preferred = (DisplayConfigGetDeviceInfo(&mut pref.header) == 0
                    && pref.width > 0
                    && pref.height > 0)
                    .then(|| {
                        if t.rotation == 2 || t.rotation == 4 {
                            (pref.height, pref.width)
                        } else {
                            (pref.width, pref.height)
                        }
                    });
                if let Some(old) = out.iter_mut().find(|x| x.index == i) {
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
                    modes,
                    target: (s.width, s.height),
                    selected: false,
                });
            }
            for s in &mut out {
                s.target = s
                    .preferred
                    .filter(|p| s.modes.contains(p))
                    .unwrap_or(s.current)
            }
            Ok(out)
        }
    }
    pub fn trial(&self, rows: &[Screen]) -> Result<(), String> {
        let mut next = self.clone();
        let fresh = self.screens()?;
        if rows.len() != fresh.len() {
            return Err("显示器连接已改变，请刷新。".into());
        }
        for r in rows {
            let f = fresh
                .iter()
                .find(|f| f.key == r.key && f.current == r.current)
                .ok_or("显示器连接已改变，请刷新。")?;
            if r.selected && r.target != r.current {
                unsafe {
                    let mode = &mut next.modes[f.index].Anonymous.sourceMode;
                    mode.width = r.target.0;
                    mode.height = r.target.1;
                    for p in &mut next.paths {
                        if p.sourceInfo.Anonymous.modeInfoIdx as usize == f.index {
                            p.targetInfo.Anonymous.modeInfoIdx = u32::MAX
                        }
                    }
                }
            }
        }
        next.apply(SDC_VALIDATE | SDC_ALLOW_CHANGES)?;
        next.apply(SDC_APPLY | SDC_ALLOW_CHANGES)
    }
}
use std::mem::size_of_val;
pub struct Screen {
    index: usize,
    pub title: String,
    pub key: String,
    pub current: Size,
    pub preferred: Option<Size>,
    pub modes: Vec<Size>,
    pub target: Size,
    pub selected: bool,
}
