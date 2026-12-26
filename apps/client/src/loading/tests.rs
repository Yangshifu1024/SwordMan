use super::*;

#[test]
fn new_or_unfinished_pipelines_reset_readiness() {
    let mut boot = Loading {
        launch: Instant::now(),
        last_progress: Instant::now() - std::time::Duration::from_secs(31),
        scene: true,
        pipelines: 0,
        stable: 0,
        frames: 0,
        preview: false,
        failed: false,
    };
    boot.rendered(0, true);
    assert_eq!(boot.stable, 0);
    assert!(boot.last_progress.elapsed().as_secs() >= 30);
    boot.rendered(4, true);
    let last_progress = boot.last_progress;
    assert!(last_progress >= boot.launch);
    boot.rendered(4, true);
    assert_eq!(boot.last_progress, last_progress);
    assert_eq!(boot.stable, 1);
    boot.rendered(5, true);
    assert_eq!(boot.stable, 0);
    boot.rendered(5, true);
    boot.rendered(5, false);
    assert_eq!(boot.stable, 0);
}
