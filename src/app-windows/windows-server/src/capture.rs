//! One window's pictures, from Windows.Graphics.Capture: the window alone,
//! whatever covers it on the guest's screen, without its cursor. Direct3D 11
//! hands them over as textures; a staging copy brings the visible part of
//! each to memory, where it becomes NV12 for the encoder.
//!
//! Windows draws with the GPU where there is one and with WARP, its software
//! rasterizer, where there is not, which is what a QEMU guest has.

use windows::core::{factory, Interface};
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BIND_FLAG,
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_RESOURCE_MISC_FLAG, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

use crate::convert::{bgra_to_nv12, Crop};

/// A Direct3D device to capture with, and the same as WinRT knows it.
pub struct Device {
    d3d: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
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

/// One window being captured.
pub struct Capture {
    device: Device,
    item: GraphicsCaptureItem,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    staging: Option<(ID3D11Texture2D, u32, u32)>,
}

impl Capture {
    pub fn new(device: Device, window: HWND) -> windows::core::Result<Self> {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(window)? };
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device.winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;
        eprintln!(
            "capturing a {}x{} window with {} Direct3D",
            size.Width, size.Height, device.driver
        );
        let session = pool.CreateCaptureSession(&item)?;
        // The host draws its own pointer, and its own window edges.
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture()?;
        Ok(Capture {
            device,
            item,
            pool,
            session,
            size,
            staging: None,
        })
    }

    /// The window's newest picture since the last, if it drew one. `visible`
    /// is the part of the window's own rectangle to keep, which leaves out
    /// the invisible borders Windows gives a window to be resized by.
    pub fn next(
        &mut self,
        visible: impl FnOnce(SizeInt32) -> Option<Crop>,
        out: &mut Vec<u8>,
    ) -> windows::core::Result<Option<(u32, u32)>> {
        let mut newest = None;
        // Only the newest matters; the older ones are given back.
        while let Ok(frame) = self.pool.TryGetNextFrame() {
            newest = Some(frame);
        }
        let Some(frame) = newest else {
            return Ok(None);
        };
        let content = frame.ContentSize()?;
        if content.Width != self.size.Width || content.Height != self.size.Height {
            // The window changed size: later frames come at the new one.
            self.size = content;
            self.pool.Recreate(
                &self.device.winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                content,
            )?;
        }
        let Some(crop) = visible(content) else {
            return Ok(None);
        };
        let surface = frame.Surface()?;
        let texture: ID3D11Texture2D = unsafe {
            surface
                .cast::<IDirect3DDxgiInterfaceAccess>()?
                .GetInterface()?
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        // The frame's texture may be larger than its content.
        let Some(crop) = crop.fit(
            (desc.Width as usize).min(content.Width.max(0) as usize),
            (desc.Height as usize).min(content.Height.max(0) as usize),
        ) else {
            return Ok(None);
        };

        let (width, height) = (crop.width as u32, crop.height as u32);
        if !matches!(&self.staging, Some((_, w, h)) if (*w, *h) == (width, height)) {
            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: desc.Format,
                SampleDesc: desc.SampleDesc,
                Usage: D3D11_USAGE_STAGING,
                BindFlags: D3D11_BIND_FLAG(0).0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: D3D11_RESOURCE_MISC_FLAG(0).0 as u32,
            };
            let mut staging = None;
            unsafe {
                self.device
                    .d3d
                    .CreateTexture2D(&staging_desc, None, Some(&mut staging))?;
            }
            self.staging = Some((staging.unwrap(), width, height));
        }
        let staging = &self.staging.as_ref().unwrap().0;
        let region = D3D11_BOX {
            left: crop.x as u32,
            top: crop.y as u32,
            front: 0,
            right: (crop.x + crop.width) as u32,
            bottom: (crop.y + crop.height) as u32,
            back: 1,
        };
        unsafe {
            self.device.context.CopySubresourceRegion(
                staging,
                0,
                0,
                0,
                0,
                &texture,
                0,
                Some(&region),
            );
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.device
                .context
                .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let bytes = std::slice::from_raw_parts(
                mapped.pData as *const u8,
                mapped.RowPitch as usize * crop.height,
            );
            bgra_to_nv12(
                bytes,
                mapped.RowPitch as usize,
                Crop {
                    x: 0,
                    y: 0,
                    width: crop.width,
                    height: crop.height,
                },
                out,
            );
            self.device.context.Unmap(staging, 0);
        }
        Ok(Some((width, height)))
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
        let _ = &self.item;
    }
}
