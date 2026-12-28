use std::sync::Mutex;

// The native desktop keeps one independent selection per navigation page.
static SELECTION: Mutex<[usize; 6]> = Mutex::new([0; 6]);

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
