//! CI only (alpha.149): a stand-in game for `rs-bench present`. It presents a cleared frame about every 10 ms for the
//! given seconds through a composition swap chain (no window needed), so DXGI's Present events have something to count.
//! `present_test [seconds]`

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::core::Interface;
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    unsafe {
        let (mut device, mut ctx) = (None, None);
        let make = |t, d: &mut Option<ID3D11Device>, c: &mut Option<ID3D11DeviceContext>| {
            D3D11CreateDevice(
                None,
                t,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(d),
                None,
                Some(c),
            )
        };
        if make(D3D_DRIVER_TYPE_HARDWARE, &mut device, &mut ctx).is_err() {
            make(D3D_DRIVER_TYPE_WARP, &mut device, &mut ctx)?;
        }
        let (device, ctx) = (device.unwrap(), ctx.unwrap());
        let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: 640,
            Height: 480,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let chain = factory.CreateSwapChainForComposition(&device, &desc, None)?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        let mut n = 0u64;
        while std::time::Instant::now() < end {
            let back: ID3D11Texture2D = chain.GetBuffer(0)?;
            let mut rtv = None;
            device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            ctx.ClearRenderTargetView(rtv.as_ref().unwrap(), &[0.1, 0.2, (n % 100) as f32 / 100.0, 1.0]);
            chain.Present(0, DXGI_PRESENT(0)).ok()?;
            n += 1;
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        println!("present_test: {n} frames in {secs} s");
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
