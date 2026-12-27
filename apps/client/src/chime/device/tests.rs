use super::*;

#[test]
fn stereo_fifo_handles_underruns_and_non_native_rates() {
    for rate in [24_000, 44_100, 48_000, 96_000] {
        let q = Arc::new(ArrayQueue::new(6));
        let mut input = Input::new(q.clone());
        let step = HZ as f32 / rate as f32;
        assert_eq!(input.sample(step), [0.; 2]);
        for _ in 0..5 {
            q.push([[0.12, -0.3]; 960]).unwrap();
        }
        for i in 0..rate / 10 - 1 {
            let [l, r] = input.sample(step);
            if i > 1 {
                assert!((l - 0.12).abs() < 1e-5 && (r + 0.3).abs() < 1e-5);
            }
        }
        for _ in 0..6 {
            input.sample(step);
        }
        assert_eq!(input.sample(step), [0.; 2]);
        assert!(q.is_empty());
    }
}

#[test]
fn producer_stops_decoding_on_mute_and_exits_even_if_the_fifo_is_full() {
    let fifo = Arc::new(ArrayQueue::new(2));
    let (tx, rx) = sync_channel(2);
    let other = fifo.clone();
    let handle = thread::spawn(move || produce(rx, &other));
    let wait_full = || {
        let limit = std::time::Instant::now() + Duration::from_secs(5);
        while !fifo.is_full() {
            assert!(std::time::Instant::now() < limit);
            thread::sleep(Duration::from_millis(3));
        }
    };
    tx.send(Some(Music::Town)).unwrap();
    wait_full();
    assert!(
        fifo.pop()
            .unwrap()
            .iter()
            .flatten()
            .any(|v| v.abs() > 0.00001)
    );
    wait_full();
    tx.send(None).unwrap();
    // While muted the worker must still wake for a new choice or shutdown.
    tx.send(Some(Music::Path)).unwrap();
    fifo.pop();
    wait_full();
    drop(tx);
    handle.join().unwrap();
}
