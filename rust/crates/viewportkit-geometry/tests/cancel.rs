// SPDX-License-Identifier: MPL-2.0
//! A cancelled context stops a long chain of booleans.

use std::thread;
use std::time::Instant;

use viewportkit_generators::{BuildError, CancelFlag, Context};
use viewportkit_geometry::Solid;

/// Overlapping spheres in a row: every neighbour needs a real boolean.
fn spheres(count: usize) -> Vec<Solid> {
    (0..count)
        .map(|k| Solid::sphere_segments(2.0, 48).translate([k as f64 * 1.5, 0.0, 0.0]))
        .collect()
}

/// A chain of booleans, one at a time, with a checkpoint between each.
fn chain(solids: &[Solid], cx: &Context) -> Result<Solid, BuildError> {
    let mut joined = Solid::empty();
    for s in solids {
        cx.checkpoint()?;
        joined = joined.union(s);
    }
    Ok(joined.check()?)
}

#[test]
fn a_cancelled_context_stops_before_any_work() {
    let flag = CancelFlag::new();
    flag.cancel();
    let cx = Context::default().with_cancel(flag);
    let solids = spheres(4);
    assert_eq!(
        Solid::union_all_checked(&solids, &cx).unwrap_err(),
        BuildError::Cancelled
    );
    assert_eq!(
        Solid::cube([1.0; 3])
            .difference_all_checked(&solids, &cx)
            .unwrap_err(),
        BuildError::Cancelled
    );
    assert_eq!(chain(&solids, &cx).unwrap_err(), BuildError::Cancelled);
}

#[test]
fn an_uncancelled_context_builds() {
    let solids = spheres(6);
    let cx = Context::default();
    let checked = Solid::union_all_checked(&solids, &cx).unwrap();
    let plain = Solid::union_all(&solids);
    assert!((checked.volume() - plain.volume()).abs() < 1e-9);
    assert_eq!(checked.piece_count(), 1);
}

/// Cancels a tenth of the way through and checks the run stopped well before its end, so the
/// cancel was seen inside the run, not only by a checkpoint after it.
fn cancel_midway(run: impl Fn(&Context) -> Result<Solid, BuildError>) {
    run(&Context::default()).expect("warm-up");
    let full = {
        let start = Instant::now();
        run(&Context::default()).expect("uncancelled");
        start.elapsed()
    };
    let flag = CancelFlag::new();
    let cx = Context::default().with_cancel(flag.clone());
    let delay = full / 10;
    let canceller = thread::spawn(move || {
        thread::sleep(delay);
        flag.cancel();
    });
    let start = Instant::now();
    let result = run(&cx);
    let stopped = start.elapsed();
    canceller.join().unwrap();
    println!("full run {full:?}; cancelled after {delay:?}, stopped after {stopped:?}");
    assert_eq!(result.unwrap_err(), BuildError::Cancelled);
    assert!(
        stopped < full / 2,
        "stopped after {stopped:?}, not well before the full {full:?}"
    );
}

#[test]
fn cancelling_stops_a_long_chain_midway() {
    let solids = spheres(40);
    cancel_midway(|cx| chain(&solids, cx));
}

#[test]
fn cancelling_stops_a_long_batch_midway() {
    let solids = spheres(40);
    cancel_midway(|cx| Solid::union_all_checked(&solids, cx));
}
