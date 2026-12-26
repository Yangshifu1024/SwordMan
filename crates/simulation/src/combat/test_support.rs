use super::*;

impl Combat {
    pub fn begin(&mut self, air: bool, progress: &Progress, field: bool) {
        self.begin_for(School::Swordsman, air, progress, field)
    }
}
