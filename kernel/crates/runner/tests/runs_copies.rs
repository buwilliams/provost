//! A working copy of a run's own, beside its line's, is made only where he
//! opens a terminal on a run: a line's session and the kernel's own jobs
//! work in the line's copy. One that still stands after its run has ended
//! is closed at the next start.

mod support;

use provost_front::model::RunHow;
use support::*;

#[test]
fn a_copy_whose_run_has_ended_and_still_stands_is_closed_at_the_next_start() {
    let mut world = world();
    pebble(&world, &["fake: work"]);
    world.go();
    let run = world.start_session();
    assert_eq!(world.ended(&run).end.unwrap().how, RunHow::Turn);
    world.settled();
    // The kernel stops, and the ended run's copy stands again, as where the kernel was killed before it closed it.
    world.stop_runner();
    let copy = provost_runner::copies::prepare_own(&world.front.home().work(), PEBBLE, 1, &run, world.remote().to_str().unwrap(), "main").unwrap();
    assert!(copy == world.own_copy(&run) && copy.join(".git").exists());
    world.go();
    world.wait("the ended run's copy to be removed at the start", || !world.own_copy(&run).exists());
    assert!(world.working_copy().join(".git").exists());
}
