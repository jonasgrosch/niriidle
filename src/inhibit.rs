use crate::config::InhibitMode;

#[derive(Debug, Default)]
pub struct InhibitState {
    pub mode: InhibitMode,
    pub is_locked: bool,
    pub is_idled: bool,
}

impl InhibitState {
    pub fn should_inhibit_now(&self) -> bool {
        match self.mode {
            InhibitMode::None => false,
            InhibitMode::Normal => true,
            InhibitMode::Auto => true,
            InhibitMode::WaitUntilLocked => self.is_locked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inhibit_modes() {
        let mut s = InhibitState { mode: InhibitMode::None, is_locked: false, is_idled: false };
        assert!(!s.should_inhibit_now());
        s.mode = InhibitMode::Normal;
        assert!(s.should_inhibit_now());
        s.mode = InhibitMode::WaitUntilLocked;
        s.is_locked = false;
        assert!(!s.should_inhibit_now());
        s.is_locked = true;
        assert!(s.should_inhibit_now());
    }
}


