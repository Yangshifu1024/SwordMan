// Installed only in the isolated Metal backend, beside metal/mod.rs.
use super::{MTLDrawable, NonNull, ProtocolObject, Surface};
use block2::RcBlock;

// Resolves to the matching capacity build of the application. No file I/O or
// Objective-C objects cross the ABI, and no callbacks hold the drawable.
unsafe extern "C" {
    fn swordman_probe_submit(surface: usize, drawable_id: usize) -> usize;
    fn swordman_probe_complete(ticket: usize, presented: f64);
}

pub(super) fn register(surface: &Surface, drawable: &ProtocolObject<dyn MTLDrawable>) {
    let ticket = unsafe {
        swordman_probe_submit(core::ptr::from_ref(surface).addr(), drawable.drawableID())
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
