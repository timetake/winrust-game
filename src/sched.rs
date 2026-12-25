//! Task Scheduler through COM: enabled state, on/off and the list of enabled tasks, by full path (alpha.219: shared by
//! rs-tune and rs-bench).
use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::TaskScheduler::{IRegisteredTask, ITaskService, TASK_ENUM_HIDDEN, TASK_TRIGGER_TYPE2, TaskScheduler};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

pub struct Tasks(ITaskService);

impl Tasks {
    pub fn open() -> Option<Tasks> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).ok()?;
            let v = VARIANT::default();
            s.Connect(&v, &v, &v, &v).ok()?;
            Some(Tasks(s))
        }
    }
    fn get(&self, path: &str) -> Option<IRegisteredTask> {
        let (folder, name) = path.rsplit_once('\\')?;
        let folder = if folder.is_empty() { "\\" } else { folder };
        unsafe { self.0.GetFolder(&BSTR::from(folder)).and_then(|f| f.GetTask(&BSTR::from(name))).ok() }
    }
    /// None when the task does not exist on this machine.
    pub fn enabled(&self, path: &str) -> Option<bool> {
        self.get(path).and_then(|t| unsafe { t.Enabled() }.ok()).map(|v| v.as_bool())
    }
    pub fn set(&self, path: &str, on: bool) -> bool {
        self.get(path).is_some_and(|t| unsafe { t.SetEnabled(if on { VARIANT_TRUE } else { VARIANT_FALSE }) }.is_ok())
    }
    /// alpha.215: every enabled task (hidden ones too) with the kinds of its triggers, read only.
    /// alpha.242: and when it last ran (Task Scheduler's LastRunTime, an OLE date: days since 1899-12-30).
    pub fn all_enabled(&self) -> Vec<(String, Vec<&'static str>, Option<f64>)> {
        let mut out = vec![];
        let mut folders = vec![String::from("\\")];
        while let Some(f) = folders.pop() {
            let Ok(folder) = (unsafe { self.0.GetFolder(&BSTR::from(f.as_str())) }) else { continue };
            if let Ok(subs) = unsafe { folder.GetFolders(0) } {
                let n = unsafe { subs.Count() }.unwrap_or(0);
                for i in 1..=n {
                    if let Ok(sub) = unsafe { subs.get_Item(&VARIANT::from(i)) }
                        && let Ok(p) = unsafe { sub.Path() }
                    {
                        folders.push(String::from_utf16_lossy(&p));
                    }
                }
            }
            let Ok(tasks) = (unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) }) else { continue };
            let n = unsafe { tasks.Count() }.unwrap_or(0);
            for i in 1..=n {
                let Ok(t) = (unsafe { tasks.get_Item(&VARIANT::from(i)) }) else { continue };
                if !unsafe { t.Enabled() }.is_ok_and(|v| v.as_bool()) {
                    continue;
                }
                let Ok(path) = (unsafe { t.Path() }) else { continue };
                let mut kinds = vec![];
                if let Ok(trig) = unsafe { t.Definition() }.and_then(|d| unsafe { d.Triggers() }) {
                    let mut c = 0;
                    let _ = unsafe { trig.Count(&mut c) };
                    for j in 1..=c {
                        if let Ok(x) = unsafe { trig.get_Item(j) } {
                            let mut ty = TASK_TRIGGER_TYPE2(0);
                            if unsafe { x.Type(&mut ty) }.is_ok() {
                                kinds.push(crate::tune::trigger_kind(ty.0));
                            }
                        }
                    }
                }
                let last = unsafe { t.LastRunTime() }.ok();
                out.push((String::from_utf16_lossy(&path), kinds, last));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}
