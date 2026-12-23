// Installed only in the isolated Metal backend, beside metal/mod.rs.
use super::{
    CommandBuffer, MTLCommandBuffer, MTLCommandBufferStatus, MTLDrawable, NonNull, ProtocolObject,
    Surface, SurfaceTexture,
};
use block2::RcBlock;

// Resolves to the matching capacity build of the application. No file I/O or
// Objective-C objects cross the ABI, and no callbacks hold the drawable.
unsafe extern "C" {
    fn swordman_probe_gpu_submit(object: usize, drawable_id: usize, buffers: usize) -> usize;
    fn swordman_probe_gpu_complete(ticket: usize, start: f64, end: f64);
    fn swordman_probe_submit(surface: usize, object: usize, drawable_id: usize) -> usize;
    fn swordman_probe_complete(ticket: usize, presented: f64);
}

fn identity(drawable: &ProtocolObject<dyn MTLDrawable>) -> usize {
    // drawableID is scoped to a layer. Match the same retained object across
    // submit and present even when multiple layers start at zero.
    core::ptr::from_ref(drawable).addr()
}

pub(super) fn track(commands: &[&CommandBuffer], surfaces: &[&SurfaceTexture]) {
    if commands.is_empty() {
        return;
    }
    // wgpu-core gives us a submit-wide list, not a CB-to-texture map. Record
    // all of the actual buffers supplied by core, excluding the HAL's separate
    // presentation, wait, and empty signal command buffers.
    for surface in surfaces {
        let drawable = &*surface.drawable;
        let ticket = unsafe {
            swordman_probe_gpu_submit(identity(drawable), drawable.drawableID(), commands.len())
        };
        if ticket == 0 {
            continue;
        }
        // A block can be registered on several buffers. Its only capture is
        // an integer ticket. Metal copies it and provides the completed CB.
        let block = RcBlock::new(move |object: NonNull<ProtocolObject<dyn MTLCommandBuffer>>| {
            // SAFETY: valid for the duration of this completion. These two
            // documented properties return CFTimeInterval (double) in host
            // seconds, independent of when Metal happens to run this block.
            let command = unsafe { object.as_ref() };
            let (start, end): (f64, f64) = if command.status() == MTLCommandBufferStatus::Completed {
                unsafe {
                    (
                        objc2::msg_send![command, GPUStartTime],
                        objc2::msg_send![command, GPUEndTime],
                    )
                }
            } else {
                (0., 0.)
            };
            unsafe { swordman_probe_gpu_complete(ticket, start, end) };
        });
        for command in commands {
            unsafe { command.raw.addCompletedHandler(RcBlock::as_ptr(&block)) };
        }
    }
}

pub(super) fn register(surface: &Surface, drawable: &ProtocolObject<dyn MTLDrawable>) {
    let ticket = unsafe {
        swordman_probe_submit(
            core::ptr::from_ref(surface).addr(),
            identity(drawable),
            drawable.drawableID(),
        )
    };
    if ticket == 0 {
        return;
    }
    let block = RcBlock::new(move |object: NonNull<ProtocolObject<dyn MTLDrawable>>| {
        // MTLDrawable.h: presentedTime is host time in seconds, zero when the
        // frame was skipped. Reading the property requires no callback clock.
        // SAFETY: the callback's drawable is valid for this invocation. The
        // documented selector returns CFTimeInterval, a double on macOS.
        let time: f64 = unsafe { objc2::msg_send![object.as_ref(), presentedTime] };
        unsafe { swordman_probe_complete(ticket, time) };
    });
    // As in wgpu-hal's addCompletedHandler path, Metal copies this block
    // during registration. Its only capture is an integer ticket.
    unsafe { drawable.addPresentedHandler(RcBlock::as_ptr(&block)) };
}
