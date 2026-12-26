use super::*;

#[test]
fn oasis_crew() {
    assert!(beast(SandRam));
    check(&[SandRam, Blowgun, DuneChief]);
}
