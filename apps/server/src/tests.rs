use super::*;

#[test]
fn token_bucket_absorbs_outbox_burst_and_60hz_steady_load_with_heartbeats() {
    let mut t = Instant::now();
    let mut limiter = RateLimiter::new(t);
    // Simulate a 64-message client outbox flush arriving in a single TCP burst.
    for _ in 0..64 {
        assert!(limiter.allow_action(t));
    }
    // Follow immediately with 5 seconds of 60 Hz active autopilot intents and 1 Hz pings.
    for step in 0..(5 * 60) {
        t += Duration::from_nanos(16_666_667);
        if step % 60 == 0 {
            assert!(limiter.allow_ping(t));
        }
        assert!(limiter.allow_action(t), "rejected at 60 Hz step {step}");
    }
    // A sustained flood well above 90/s drains the action bucket and is rejected.
    let mut rejected = false;
    for _ in 0..200 {
        if !limiter.allow_action(t) {
            rejected = true;
            break;
        }
    }
    assert!(rejected);
    // Heartbeats stay isolated from an exhausted gameplay action bucket,
    // while still capping malicious ping floods.
    assert!(limiter.allow_ping(t));
    let mut ping_rejected = false;
    for _ in 0..40 {
        if !limiter.allow_ping(t) {
            ping_rejected = true;
            break;
        }
    }
    assert!(ping_rejected);
}

#[tokio::test]
async fn lease_renewal_survives_transient_failures_and_stops_on_expiry_or_sustained_outage() {
    let period = Duration::from_millis(10);
    let retry = Duration::from_millis(4);
    let safety = Duration::from_millis(150);
    let mut results = VecDeque::from([
        Err(ErrorCode::Unavailable),
        Err(ErrorCode::Unavailable),
        Err(ErrorCode::Unavailable),
        Ok(()),
        Err(ErrorCode::Expired),
    ]);
    let (res, reason) = renew_with(42, 7, period, retry, safety, || {
        let next = results.pop_front().unwrap();
        async move { next }
    })
    .await;
    assert_eq!(res, Err(ErrorCode::Expired));
    assert_eq!(reason, metrics::DisconnectEvent::LeaseExpired);
    assert!(results.is_empty());

    // Four consecutive Unavailable responses disconnect before the lease window expires.
    let started = Instant::now();
    let mut attempts = 0usize;
    let (res, reason) = renew_with(99, 3, period, retry, safety, || {
        attempts += 1;
        async { Err(ErrorCode::Unavailable) }
    })
    .await;
    assert_eq!(res, Err(ErrorCode::Unavailable));
    assert_eq!(reason, metrics::DisconnectEvent::RenewFailed);
    assert_eq!(attempts, 4);
    assert!(started.elapsed() < safety);
}
