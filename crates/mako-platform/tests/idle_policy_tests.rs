use std::time::{Duration, Instant};

use mako_platform::IdleMemoryPolicy;

#[test]
fn startup_trim_fires_once_after_500ms() {
    let t0 = Instant::now();
    let mut policy = IdleMemoryPolicy::new(t0);
    assert!(!policy.should_startup_trim(t0 + Duration::from_millis(499)));
    assert!(policy.should_startup_trim(t0 + Duration::from_millis(500)));
    policy.mark_startup_trim_done();
    assert!(!policy.should_startup_trim(t0 + Duration::from_secs(10)));
}

#[test]
fn idle_release_drops_dib_after_2s_or_immediately_on_minimize() {
    let t0 = Instant::now();
    let mut policy = IdleMemoryPolicy::new(t0);
    policy.mark_frame_presented(t0);
    assert!(!policy.should_release_dib(t0 + Duration::from_millis(1999)));
    assert!(policy.should_release_dib(t0 + Duration::from_millis(2000)));

    policy.mark_frame_presented(t0 + Duration::from_secs(3));
    policy.set_minimized(true);
    assert!(policy.should_release_dib(t0 + Duration::from_secs(3)));
}

#[test]
fn next_deadline_is_none_once_trimmed_and_released() {
    let t0 = Instant::now();
    let mut policy = IdleMemoryPolicy::new(t0);
    policy.mark_frame_presented(t0);
    assert!(policy.next_deadline().is_some());

    policy.mark_startup_trim_done();
    policy.mark_dib_released();
    assert!(
        policy.next_deadline().is_none(),
        "must block indefinitely in idle once settled"
    );
}

#[test]
fn never_releases_dib_mid_animation_and_resets_idle_clock_on_settle() {
    let t0 = Instant::now();
    let mut policy = IdleMemoryPolicy::new(t0);
    policy.mark_frame_presented(t0);
    policy.set_animating(true, t0);
    assert!(!policy.should_release_dib(t0 + Duration::from_secs(5)));

    let settled = t0 + Duration::from_secs(5);
    policy.set_animating(false, settled);
    assert!(!policy.should_release_dib(settled + Duration::from_millis(1500)));
    assert!(policy.should_release_dib(settled + Duration::from_secs(2)));
}
