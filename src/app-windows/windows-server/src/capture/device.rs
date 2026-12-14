//! The Direct3D device pictures are captured with.

use windows::core::Interface;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;

/// A Direct3D device to capture with, and the same as WinRT knows it.
pub struct Device {
    pub(super) d3d: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
    pub(super) winrt: IDirect3DDevice,
    /// "hardware" or "software", as Direct3D draws.
    pub driver: &'static str,
}

impl Device {
    pub fn new() -> windows::core::Result<Self> {
        let make = |driver: D3D_DRIVER_TYPE| unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map(|()| (device.unwrap(), context.unwrap()))
        };
        let (driver, (d3d, context)) = match make(D3D_DRIVER_TYPE_HARDWARE) {
            Ok(pair) => ("hardware", pair),
            Err(_) => ("software", make(D3D_DRIVER_TYPE_WARP)?),
        };
        let winrt: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)? }.cast()?;
        Ok(Device {
            d3d,
            context,
            winrt,
            driver,
        })
    }
}
