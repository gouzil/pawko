use std::sync::Mutex;

// The native desktop keeps one independent selection per navigation page.
static SELECTION: Mutex<[usize; 7]> = Mutex::new([0; 7]);

#[no_mangle]
pub extern "C" fn pawko_select(page: usize, index: usize) {
    if let Ok(mut state) = SELECTION.lock() {
        if let Some(value) = state.get_mut(page) { *value = index; }
    }
}

#[no_mangle]
pub extern "C" fn pawko_selected(page: usize, count: usize) -> usize {
    if count == 0 { return 0; }
    SELECTION.lock().ok().and_then(|state| state.get(page).copied()).unwrap_or(0).min(count - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selections_are_independent_and_bounded() {
        pawko_select(0, 2);
        pawko_select(1, 4);
        assert_eq!(pawko_selected(0, 3), 2);
        assert_eq!(pawko_selected(1, 2), 1);
        assert_eq!(pawko_selected(9, 0), 0);
    }
}

// Voice is owned by the main conversation; text may target an explicit task.
#[no_mangle]
pub extern "C" fn pawko_route(source: i32, task: i32) -> i32 {
    if !(0..=2).contains(&source) || !(0..=1).contains(&task) || (source == 2 && task == 1) { 0 } else { 1 }
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    #[test]
    fn voice_never_targets_a_browsed_task() {
        assert_eq!(pawko_route(0, 1), 1);
        assert_eq!(pawko_route(1, 1), 1);
        assert_eq!(pawko_route(2, 0), 1);
        assert_eq!(pawko_route(2, 1), 0);
        assert_eq!(pawko_route(3, 0), 0);
    }
}
