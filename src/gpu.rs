//! alpha.163: whether hardware-accelerated GPU scheduling is on, read from the graphics kernel
//! (D3DKMTQueryAdapterInfo with KMTQAITYPE_WDDM_2_7_CAPS: HwSchSupported, HwSchEnabled; Microsoft's d3dkmthk.h docs).
//! Read-only: the switch stays in Settings > System > Display > Graphics. Sessions record it, so `rs-session history`
//! compares games with it on and off instead of mixing them.
use windows_sys::Wdk::Graphics::Direct3D::*;

/// (supported, enabled) for each GPU the graphics kernel lists.
pub fn scheduling() -> Vec<(bool, bool)> {
    let mut out = vec![];
    unsafe {
        let mut e = D3DKMT_ENUMADAPTERS2::default();
        if D3DKMTEnumAdapters2(&mut e) != 0 || e.NumAdapters == 0 {
            return out;
        }
        let mut list = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
        e.pAdapters = list.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut e) != 0 {
            return out;
        }
        for a in &list[..e.NumAdapters as usize] {
            let mut caps = D3DKMT_WDDM_2_7_CAPS::default();
            let mut q = D3DKMT_QUERYADAPTERINFO {
                hAdapter: a.hAdapter,
                Type: KMTQAITYPE_WDDM_2_7_CAPS,
                pPrivateDriverData: (&mut caps as *mut D3DKMT_WDDM_2_7_CAPS).cast(),
                PrivateDriverDataSize: size_of::<D3DKMT_WDDM_2_7_CAPS>() as u32,
            };
            // an older driver (before WDDM 2.7) does not answer: no hardware scheduling there
            if D3DKMTQueryAdapterInfo(&mut q) == 0 {
                let v = caps.Anonymous.Value;
                out.push((v & 1 != 0, v & 2 != 0));
            } else {
                out.push((false, false));
            }
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
        }
    }
    out
}

/// One word for the options line: on, off, or unsupported.
pub fn scheduling_word() -> &'static str {
    crate::gpu_word(&scheduling())
}

/// alpha.214: Windows 11's "Optimizations for windowed games" (Settings, System, Display, Graphics), which moves
/// windowed and windowed-fullscreen DirectX 10/11 games to the flip presentation model; read from the user's
/// DirectXUserGlobalSettings text ("SwapEffectUpgradeEnable=1;..."). "default" when the switch was never touched.
pub fn windowed_optimizations(settings: Option<&str>) -> &'static str {
    match settings.and_then(|t| t.split(';').find_map(|p| p.trim().strip_prefix("SwapEffectUpgradeEnable="))) {
        Some("1") => "on",
        Some("0") => "off",
        _ => "default",
    }
}

#[cfg(test)]
mod windowed_tests {
    #[test]
    fn windowed_optimizations() {
        assert_eq!(super::windowed_optimizations(Some("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;")), "on");
        assert_eq!(super::windowed_optimizations(Some("SwapEffectUpgradeEnable=0;")), "off");
        assert_eq!(super::windowed_optimizations(Some("VRROptimizeEnable=1;")), "default");
        assert_eq!(super::windowed_optimizations(None), "default");
    }
}
