//! Avoid Win32's modal move/size loop: it starves the UI thread shared by
//! every session. Keep winit's normal pointer capture and release path.
use super::*;
use i_slint_backend_winit::winit::window::ResizeDirection;

#[cfg(not(windows))]
pub(super) fn begin<T: slint::ComponentHandle + 'static>(w: &T, edge: Option<ResizeDirection>) {
    w.window().with_winit_window(|ww| {
        let _ = match edge {
            Some(d) => ww.drag_resize_window(d),
            None => ww.drag_window(),
        };
    });
    schedule_slint_pointer_ungrab(w.as_weak());
}

#[cfg(any(windows, test))]
fn axis(start: i32, size: i32, delta: i32, low: bool, high: bool, min: i32) -> (i32, i32) {
    if low {
        let change = delta.min(size - min);
        (start + change, size - change)
    } else if high {
        (start, (size + delta).max(min))
    } else {
        (start, size)
    }
}

#[cfg(windows)]
pub(super) fn begin<T: slint::ComponentHandle + 'static>(w: &T, edge: Option<ResizeDirection>) {
    use i_slint_backend_winit::winit::dpi::{PhysicalPosition, PhysicalSize};
    use std::time::Duration;
    use ResizeDirection::*;
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetSystemMetrics(index: i32) -> i32;
    }
    thread_local! {static DRAG:slint::Timer=slint::Timer::default();}
    let Some((x, y)) = file_drop::cursor_pos() else {
        return;
    };
    let weak = w.as_weak();
    let mut origin = w.window().position();
    let size = w.window().size();
    let mut last = (x, y);
    let mut anchor = (x, y);
    let mut restore = w.window().is_maximized();
    let key = if unsafe { GetSystemMetrics(23) } != 0 {
        2
    } else {
        1
    };
    DRAG.with(|timer| {
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(12),
            move || {
                let stop = || DRAG.with(|t| t.stop());
                let (Some(w), Some(pos)) = (weak.upgrade(), file_drop::cursor_pos()) else {
                    return stop();
                };
                if !w.window().is_visible() {
                    return stop();
                }
                let released = unsafe { GetAsyncKeyState(key) } >= 0;
                if released {
                    stop();
                }
                if pos == last && !released || released && last == (x, y) && last == pos {
                    return;
                }
                last = pos;
                w.window().with_winit_window(|ww| {
                    if !ww.has_focus() {
                        return stop();
                    }
                    if restore {
                        if edge.is_some() {
                            return stop();
                        }
                        if (pos.0 - x).abs() + (pos.1 - y).abs() < 4 {
                            return;
                        }
                        ww.set_maximized(false);
                        let width = ww.inner_size().width as f64;
                        origin.x = pos.0
                            - (((x - origin.x) as f64 / size.width.max(1) as f64) * width) as i32;
                        origin.y = pos.1 - (y - origin.y);
                        anchor = pos;
                        restore = false;
                    }
                    let (dx, dy) = (pos.0 - anchor.0, pos.1 - anchor.1);
                    if let Some(d) = edge {
                        let scale = ww.scale_factor();
                        let (left, width) = axis(
                            origin.x,
                            size.width as i32,
                            dx,
                            matches!(d, West | NorthWest | SouthWest),
                            matches!(d, East | NorthEast | SouthEast),
                            (320. * scale) as i32,
                        );
                        let (top, height) = axis(
                            origin.y,
                            size.height as i32,
                            dy,
                            matches!(d, North | NorthEast | NorthWest),
                            matches!(d, South | SouthEast | SouthWest),
                            (200. * scale) as i32,
                        );
                        let _ =
                            ww.request_inner_size(PhysicalSize::new(width as u32, height as u32));
                        let actual = ww.inner_size();
                        let left = if matches!(d, West | NorthWest | SouthWest) {
                            left + width - actual.width as i32
                        } else {
                            left
                        };
                        let top = if matches!(d, North | NorthEast | NorthWest) {
                            top + height - actual.height as i32
                        } else {
                            top
                        };
                        ww.set_outer_position(PhysicalPosition::new(left, top));
                    } else {
                        ww.set_outer_position(PhysicalPosition::new(origin.x + dx, origin.y + dy));
                        if released {
                            if let Some([left, top, width, height]) =
                                resource_ui::monitor_work_area(ww)
                            {
                                let margin = 6. * ww.scale_factor();
                                if (pos.1 as f64 - top).abs() <= margin {
                                    ww.set_maximized(true);
                                } else if (pos.0 as f64 - left).abs() <= margin
                                    || (pos.0 as f64 - left - width).abs() <= margin
                                {
                                    let half = width / 2.;
                                    let x = if (pos.0 as f64) < left + half {
                                        left
                                    } else {
                                        left + half
                                    };
                                    let _ = ww.request_inner_size(PhysicalSize::new(
                                        half as u32,
                                        height as u32,
                                    ));
                                    ww.set_outer_position(PhysicalPosition::new(
                                        x as i32, top as i32,
                                    ));
                                }
                            }
                        }
                    }
                });
            },
        )
    });
}

#[test]
fn resizing_preserves_opposite_edge_on_negative_monitors() {
    assert_eq!(axis(-900, 800, 750, true, false, 320), (-420, 320));
    assert_eq!(axis(-900, 800, -100, false, true, 320), (-900, 700));
    assert_eq!(axis(-900, 800, 200, false, false, 320), (-900, 800));
}
