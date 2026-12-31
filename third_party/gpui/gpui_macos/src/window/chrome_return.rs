use super::{FrameSource, MacWindowState, layout_writes};
use crate::renderer::ChromeReturn;
use objc2_quartz_core::CACurrentMediaTime;
use parking_lot::Mutex;
use std::{
    rc::Rc,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

const SETTLED_AFTER: Duration = Duration::from_millis(300);

pub(super) fn schedule(window_state: &Rc<Mutex<MacWindowState>>) {
    let mut lock = window_state.lock();
    if lock.chrome_return_task.is_some() || lock.closed.load(Ordering::Acquire) {
        return;
    }
    let mut wait = match lock.renderer.return_chrome_to_queue(CACurrentMediaTime()) {
        ChromeReturn::Bound => SETTLED_AFTER,
        ChromeReturn::Due(seconds) => Duration::from_secs_f64(seconds),
        ChromeReturn::Failed => {
            draw_with_the_link(&mut lock, window_state);
            return;
        }
        ChromeReturn::Leaving | ChromeReturn::Returned => return,
    };
    let background = lock.background_executor.clone();
    let weak = Rc::downgrade(window_state);
    lock.chrome_return_task = Some(lock.foreground_executor.spawn(async move {
        loop {
            background.timer(wait).await;
            layout_writes::after_callbacks().await;
            let Some(window_state) = weak.upgrade() else {
                return;
            };
            let mut lock = window_state.lock();
            match advance(&mut lock, &window_state) {
                Some(next) => wait = next,
                None => {
                    lock.chrome_return_task.take();
                    return;
                }
            }
        }
    }));
}

fn advance(
    state: &mut MacWindowState,
    window_state: &Rc<Mutex<MacWindowState>>,
) -> Option<Duration> {
    if state.closed.load(Ordering::Acquire) {
        return None;
    }
    match state.renderer.return_chrome_to_queue(CACurrentMediaTime()) {
        ChromeReturn::Due(seconds) => return Some(Duration::from_secs_f64(seconds)),
        ChromeReturn::Failed => {
            draw_with_the_link(state, window_state);
            return None;
        }
        ChromeReturn::Leaving | ChromeReturn::Returned => return None,
        ChromeReturn::Bound => {}
    }
    let FrameSource::Metal(frames) = &state.frame_source else {
        return None;
    };
    if state.drawable_parking.is_parked()
        || state.request_frame_callback.is_none()
        || !state.composited_groups.placed_keys().is_empty()
    {
        return None;
    }
    let still = state.last_material_change.elapsed();
    if still < SETTLED_AFTER {
        return Some(SETTLED_AFTER - still);
    }
    if frames.is_in_gesture_mode()
        || state.pending_material_motion
        || state.unpresented_frames > 0
        || !state.deferred_presents.is_empty()
        || state.native_window().inLiveResize()
    {
        return Some(SETTLED_AFTER);
    }
    state.renderer.release_chrome_surfaces();
    draw_with_the_link(state, window_state);
    None
}

fn draw_with_the_link(state: &mut MacWindowState, window_state: &Rc<Mutex<MacWindowState>>) {
    state.commit_request.require_next_frame();
    state.frame_demand.request();
    state
        .present_mode
        .after_discrete_frame(true, Instant::now());
    state.start_display_link(window_state);
}
