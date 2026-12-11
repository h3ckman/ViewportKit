// SPDX-License-Identifier: MPL-2.0
//! The C ABI (`include/viewportkit_render.h`): every call returns `VKR_OK` or an error code,
//! with the message from `vkr_last_error` on the same thread. Panics are caught and reported
//! as `VKR_ERR_INTERNAL`.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{Context, Error, FrameInput, HandleShape, Pick, Scene, Target};

pub const VKR_OK: i32 = 0;
pub const VKR_ERR_UNAVAILABLE: i32 = 1;
pub const VKR_ERR_INVALID_ARGUMENT: i32 = 2;
pub const VKR_ERR_OUT_OF_MEMORY: i32 = 3;
pub const VKR_ERR_SURFACE_LOST: i32 = 4;
pub const VKR_ERR_GPU: i32 = 5;
pub const VKR_ERR_INTERNAL: i32 = 6;

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn fail(code: i32, message: String) -> i32 {
    LAST_ERROR
        .with(|e| *e.borrow_mut() = CString::new(message.replace('\0', " ")).unwrap_or_default());
    code
}

fn code(error: Error) -> i32 {
    let code = match &error {
        Error::Unavailable(_) => VKR_ERR_UNAVAILABLE,
        Error::InvalidArgument(_) => VKR_ERR_INVALID_ARGUMENT,
        Error::OutOfMemory(_) => VKR_ERR_OUT_OF_MEMORY,
        Error::SurfaceLost(_) => VKR_ERR_SURFACE_LOST,
        Error::Gpu(_) => VKR_ERR_GPU,
    };
    fail(code, error.to_string())
}

fn guarded(body: impl FnOnce() -> Result<(), Error>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(())) => VKR_OK,
        Ok(Err(error)) => code(error),
        Err(_) => fail(VKR_ERR_INTERNAL, "the renderer panicked".into()),
    }
}

fn invalid(what: &str) -> Error {
    Error::InvalidArgument(what.into())
}

/// SAFETY for every function below: pointers are null or point to what the header says,
/// for the counts it says, and objects are used from one thread at a time.
#[unsafe(no_mangle)]
pub extern "C" fn vkr_last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ptr())
}

/// # Safety
/// `out` is a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_context_create(out: *mut *mut Context) -> i32 {
    guarded(|| {
        let out = unsafe { out.as_mut() }.ok_or_else(|| invalid("no out pointer"))?;
        *out = Box::into_raw(Box::new(Context::new_blocking()?));
        Ok(())
    })
}

/// # Safety
/// `context` came from `vkr_context_create` and nothing made from it remains.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_context_destroy(context: *mut Context) {
    if !context.is_null() {
        drop(unsafe { Box::from_raw(context) });
    }
}

/// # Safety
/// `buffer` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_context_describe(
    context: *const Context,
    buffer: *mut c_char,
    capacity: usize,
) -> usize {
    let Some(context) = (unsafe { context.as_ref() }) else {
        return 0;
    };
    let text = context.adapter_description();
    if !buffer.is_null() && capacity > 0 {
        let n = text.len().min(capacity - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), n);
            *buffer.add(n) = 0;
        }
    }
    text.len()
}

/// # Safety
/// `context` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_context_wait_idle(context: *const Context) -> i32 {
    guarded(|| {
        unsafe { context.as_ref() }
            .ok_or_else(|| invalid("no context"))?
            .wait_idle()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn vkr_scene_create() -> *mut Scene {
    Box::into_raw(Box::new(Scene::new()))
}

/// # Safety
/// `scene` came from `vkr_scene_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_destroy(scene: *mut Scene) {
    if !scene.is_null() {
        drop(unsafe { Box::from_raw(scene) });
    }
}

/// # Safety
/// `positions` (and `normals`, or null) hold `vertex_count * stride` floats; `indices` holds
/// `index_count` values; `out_id` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_add_mesh(
    context: *const Context,
    scene: *mut Scene,
    positions: *const f32,
    normals: *const f32,
    vertex_count: usize,
    stride: usize,
    indices: *const u32,
    index_count: usize,
    out_id: *mut u32,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let scene = unsafe { scene.as_mut() }.ok_or_else(|| invalid("no scene"))?;
        let out_id = unsafe { out_id.as_mut() }.ok_or_else(|| invalid("no out pointer"))?;
        if positions.is_null() || indices.is_null() || vertex_count == 0 || index_count == 0 {
            return Err(invalid("a mesh needs positions and indices"));
        }
        let floats = vertex_count
            .checked_mul(stride)
            .ok_or_else(|| invalid("too many vertices"))?;
        let positions = unsafe { std::slice::from_raw_parts(positions, floats) };
        let normals =
            (!normals.is_null()).then(|| unsafe { std::slice::from_raw_parts(normals, floats) });
        let indices = unsafe { std::slice::from_raw_parts(indices, index_count) };
        *out_id = scene.add_mesh(context, positions, normals, stride, indices)?;
        Ok(())
    })
}

/// # Safety
/// `scene` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_remove(scene: *mut Scene, id: u32) {
    if let Some(scene) = unsafe { scene.as_mut() } {
        scene.remove(id);
    }
}

/// # Safety
/// `transform` holds 16 floats and `color` 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_set_object(
    scene: *mut Scene,
    id: u32,
    transform: *const f32,
    color: *const f32,
    flags: u32,
) -> i32 {
    guarded(|| {
        let scene = unsafe { scene.as_mut() }.ok_or_else(|| invalid("no scene"))?;
        let transform = unsafe { transform.cast::<[f32; 16]>().as_ref() }
            .ok_or_else(|| invalid("no transform"))?;
        let color =
            unsafe { color.cast::<[f32; 4]>().as_ref() }.ok_or_else(|| invalid("no colour"))?;
        scene.set_object(id, transform, *color, flags)
    })
}

/// # Safety
/// `scene` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_is_outside_volume(scene: *const Scene, id: u32) -> bool {
    unsafe { scene.as_ref() }.is_some_and(|s| s.is_outside_volume(id))
}

/// # Safety
/// `context` and `scene` are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_set_bed(
    context: *const Context,
    scene: *mut Scene,
    x: f32,
    y: f32,
    z: f32,
    grid_step: f32,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let scene = unsafe { scene.as_mut() }.ok_or_else(|| invalid("no scene"))?;
        scene.set_bed(context, [x, y, z], grid_step);
        Ok(())
    })
}

/// One handle: `VKRHandle` in the header.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VkrHandle {
    pub shape: u32,
    pub transform: [f32; 16],
    pub color: [f32; 4],
}

/// # Safety
/// `handles` holds `count` handles (or is null with a count of 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_set_handles(
    scene: *mut Scene,
    handles: *const VkrHandle,
    count: usize,
) -> i32 {
    guarded(|| {
        let scene = unsafe { scene.as_mut() }.ok_or_else(|| invalid("no scene"))?;
        let handles = if count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(handles, count) }
        };
        let mut list = Vec::with_capacity(handles.len());
        for h in handles {
            let shape = match h.shape {
                0 => HandleShape::Arrow,
                1 => HandleShape::Ring,
                2 => HandleShape::Sphere,
                other => return Err(Error::InvalidArgument(format!("no handle shape {other}"))),
            };
            list.push((shape, h.transform, h.color));
        }
        scene.set_handles(&list);
        Ok(())
    })
}

/// # Safety
/// `scene` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_scene_gpu_bytes(scene: *const Scene) -> u64 {
    unsafe { scene.as_ref() }.map_or(0, Scene::gpu_bytes)
}

/// # Safety
/// `layer` is a `CAMetalLayer` that outlives the target; `out` is valid.
#[cfg(target_vendor = "apple")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_create_metal_layer(
    context: *const Context,
    layer: *mut c_void,
    width: u32,
    height: u32,
    out: *mut *mut Target,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let out = unsafe { out.as_mut() }.ok_or_else(|| invalid("no out pointer"))?;
        *out = Box::into_raw(Box::new(unsafe {
            Target::from_metal_layer(context, layer, width, height)
        }?));
        Ok(())
    })
}

/// # Safety
/// `out` is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_create_offscreen(
    context: *const Context,
    width: u32,
    height: u32,
    out: *mut *mut Target,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let out = unsafe { out.as_mut() }.ok_or_else(|| invalid("no out pointer"))?;
        *out = Box::into_raw(Box::new(Target::offscreen(context, width, height)?));
        Ok(())
    })
}

/// # Safety
/// `context` and `target` are valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_resize(
    context: *const Context,
    target: *mut Target,
    width: u32,
    height: u32,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        unsafe { target.as_mut() }
            .ok_or_else(|| invalid("no target"))?
            .resize(context, width, height)
    })
}

/// # Safety
/// Every pointer is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_draw(
    context: *const Context,
    target: *mut Target,
    scene: *const Scene,
    frame: *const FrameInput,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let target = unsafe { target.as_mut() }.ok_or_else(|| invalid("no target"))?;
        let scene = unsafe { scene.as_ref() }.ok_or_else(|| invalid("no scene"))?;
        let frame = unsafe { frame.as_ref() }.ok_or_else(|| invalid("no frame"))?;
        target.draw(context, scene, frame)
    })
}

/// # Safety
/// Every pointer is valid. `found` is set to whether an object is under the pixel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_pick(
    context: *const Context,
    target: *mut Target,
    scene: *const Scene,
    frame: *const FrameInput,
    x: f32,
    y: f32,
    out: *mut Pick,
    found: *mut bool,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let target = unsafe { target.as_mut() }.ok_or_else(|| invalid("no target"))?;
        let scene = unsafe { scene.as_ref() }.ok_or_else(|| invalid("no scene"))?;
        let frame = unsafe { frame.as_ref() }.ok_or_else(|| invalid("no frame"))?;
        let out = unsafe { out.as_mut() }.ok_or_else(|| invalid("no out pointer"))?;
        let found = unsafe { found.as_mut() }.ok_or_else(|| invalid("no found pointer"))?;
        let pick = target.pick(context, scene, frame, x, y)?;
        *found = pick.is_some();
        if let Some(pick) = pick {
            *out = pick;
        }
        Ok(())
    })
}

/// # Safety
/// `pixels` holds `capacity` bytes, at least width × height × 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_read_pixels(
    context: *const Context,
    target: *const Target,
    pixels: *mut u8,
    capacity: usize,
) -> i32 {
    guarded(|| {
        let context = unsafe { context.as_ref() }.ok_or_else(|| invalid("no context"))?;
        let target = unsafe { target.as_ref() }.ok_or_else(|| invalid("no target"))?;
        let data = target.read_pixels(context)?;
        if pixels.is_null() || capacity < data.len() {
            return Err(invalid("the pixel buffer is too small"));
        }
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), pixels, data.len()) };
        Ok(())
    })
}

/// # Safety
/// `target` came from a `vkr_target_create_*` call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_target_destroy(target: *mut Target) {
    if !target.is_null() {
        drop(unsafe { Box::from_raw(target) });
    }
}

/// # Safety
/// `frame` is null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkr_frame_init(frame: *mut FrameInput) {
    if let Some(frame) = unsafe { frame.as_mut() } {
        *frame = FrameInput::default();
    }
}
