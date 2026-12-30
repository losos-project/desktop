//! `virglrenderer.h`, as far as Vulkan needs it.

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void};
use std::os::fd::{AsRawFd, BorrowedFd};

use crate::Retired;

/// What a program's commands are.
#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Commands {
    /// `VIRTGPU_DRM_CAPSET_VENUS`: Vulkan.
    Venus = 4,
}

/// Whose memory a resource is.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Blob {
    /// `VIRGL_RENDERER_BLOB_MEM_GUEST_VRAM`
    Guest = 4,
}

/// What a resource's file is.
#[derive(Clone, Copy)]
#[repr(u32)]
pub enum File {
    /// `VIRGL_RENDERER_BLOB_FD_TYPE_DMABUF`
    DmaBuf = 1,
    /// `VIRGL_RENDERER_BLOB_FD_TYPE_SHM`
    Shared = 3,
}

/// `VIRGL_RENDERER_*`, how it is to run.
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Flag {
    /// `THREAD_SYNC`: a file can be read when a fence is done.
    Bell = 1 << 1,
    Venus = 1 << 6,
    /// `NO_VIRGL`: no OpenGL, whose shaders it would translate itself.
    NoOpenGl = 1 << 7,
    /// `RENDER_SERVER`: each program's commands in a process of their own.
    OwnProcess = 1 << 9,
}

impl Flag {
    pub const fn all() -> c_int {
        Self::Bell as c_int
            | Self::Venus as c_int
            | Self::NoOpenGl as c_int
            | Self::OwnProcess as c_int
    }
}

/// `struct virgl_renderer_callbacks`, version 3. What makes OpenGL contexts
/// is left out: there are none.
#[derive(Debug)]
#[repr(C)]
pub struct Callbacks {
    version: c_int,
    write_fence: extern "C" fn(*mut c_void, u32),
    without_opengl: [Option<extern "C" fn()>; 4],
    write_context_fence: extern "C" fn(*mut c_void, u32, u32, u64),
    get_server_fd: Option<extern "C" fn(*mut c_void, u32) -> c_int>,
    get_egl_display: Option<extern "C" fn(*mut c_void) -> *mut c_void>,
}

impl Callbacks {
    /// Fences without a program, which nobody asks for.
    extern "C" fn write_fence(_: *mut c_void, _: u32) {}

    extern "C" fn write_context_fence(cookie: *mut c_void, program: u32, ring: u32, fence: u64) {
        // SAFETY: the cookie is the one that `Renderer::start` gave, and
        // virglrenderer calls this from `Renderer::retired` alone.
        let retired = unsafe { &*cookie.cast::<RefCell<Vec<Retired>>>() };
        retired
            .borrow_mut()
            .push(Retired::new(program, ring, fence));
    }
}

impl Default for Callbacks {
    fn default() -> Self {
        Self {
            version: 3,
            write_fence: Self::write_fence,
            without_opengl: [None; 4],
            write_context_fence: Self::write_context_fence,
            get_server_fd: None,
            get_egl_display: None,
        }
    }
}

/// `struct virgl_renderer_resource_import_blob_args`
#[repr(C)]
pub struct Import {
    resource: u32,
    blob_memory: u32,
    kind: u32,
    file: c_int,
    size: u64,
}

impl Import {
    /// Windows' memory, `size` bytes of it, which the file has.
    pub fn new(resource: u32, kind: File, file: BorrowedFd, size: u64) -> Self {
        Self {
            resource,
            blob_memory: Blob::Guest as u32,
            kind: kind as u32,
            file: file.as_raw_fd(),
            size,
        }
    }
}

#[link(name = "virglrenderer")]
unsafe extern "C" {
    pub fn virgl_renderer_init(
        cookie: *mut c_void,
        flags: c_int,
        callbacks: *const Callbacks,
    ) -> c_int;
    pub fn virgl_renderer_cleanup(cookie: *mut c_void);
    pub fn virgl_renderer_get_cap_set(set: u32, version: *mut u32, size: *mut u32);
    pub fn virgl_renderer_fill_caps(set: u32, version: u32, caps: *mut c_void);
    pub fn virgl_renderer_context_create_with_flags(
        program: u32,
        flags: u32,
        length: u32,
        name: *const c_char,
    ) -> c_int;
    pub fn virgl_renderer_context_destroy(program: u32);
    pub fn virgl_renderer_resource_import_blob(import: *const Import) -> c_int;
    pub fn virgl_renderer_resource_unref(resource: u32);
    pub fn virgl_renderer_ctx_attach_resource(program: c_int, resource: c_int);
    pub fn virgl_renderer_ctx_detach_resource(program: c_int, resource: c_int);
    pub fn virgl_renderer_submit_cmd(commands: *mut c_void, program: c_int, words: c_int) -> c_int;
    pub fn virgl_renderer_context_create_fence(
        program: u32,
        flags: u32,
        ring: u32,
        fence: u64,
    ) -> c_int;
    pub fn virgl_renderer_context_poll(program: u32);
    pub fn virgl_renderer_context_get_poll_fd(program: u32) -> c_int;
}
