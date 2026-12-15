//! A Task: `/p/lantern/t/TSK-1`. `hud/src/pages/Task.tsx`.

mod support;

#[test]
fn a_task_is_one_menu_under_its_title_and_how_it_stands() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/f/FEA-9");
        walk.keys("3");
        walk.open_item("TSK-8");
        walk.holds();
        assert_eq!(walk.app.address(), "/p/lantern/t/TSK-8?f=FEA-9");
        assert_eq!(walk.way()[1..], ["FEA-9", "Tasks", "TSK-8"]);
        // How it stands is one word after its title; no sentence stands under it (item 262).
        walk.sees("TSK-8 ").sees(" · open").sees_no("made in loop").sees_no("It holds");
        let lines = walk.lines();
        let first = lines.iter().position(|line| line.starts_with(" 1 ")).expect("the menu");
        let said: Vec<&str> = lines[first..first + 6].iter().map(|line| line.split(" · ").next().unwrap()).collect();
        assert_eq!(said, [" 1 Changed here (0)", " 2 Its Features (2)", " 3 The Tasks beside it (1)", " 4 What is owed", " 5 History", " 6 Provost Agent"]);
        assert_eq!(lines[first + 6], "x Delete · s Sources");
        assert_eq!(lines[first + 7], "1-6 open · Tab type · 0 or Esc back · q leave");
        // The Features it holds, each a row that opens it.
        walk.keys("2").holds();
        walk.sees(" 1 FEA-9 Follow a shared shelf").sees(" 2 FEA-10 ").sees("It holds “done” on FEA-9 and FEA-10, until").sees("Made in loop LOOP-5");
        walk.keys("2");
        assert_eq!(walk.app.address(), "/p/lantern/f/FEA-10");
        walk.keys("<<");
        assert_eq!(walk.way().last().map(String::as_str), Some("TSK-8"));
        // The Tasks beside it: this one is marked, and opens nothing.
        walk.keys("3").holds();
        walk.sees("The Tasks of FEA-9: this one is marked.").sees("▸ TSK-8").sees("this one");
        let marked = walk.digit_of("▸ TSK-8").expect("its row");
        walk.keys(&marked.to_string());
        assert_eq!(walk.app.address(), "/p/lantern/t/TSK-8?f=FEA-9");
        walk.open_item("TSK-9");
        assert_eq!(walk.app.address(), "/p/lantern/t/TSK-9?f=FEA-9");
        walk.holds().sees("TSK-9 ");
        walk.keys("4").holds();
        walk.sees("Said of it before:").sees("Waits on whether a follower");
        walk.keys("<<<");
        assert_eq!(walk.way().last().map(String::as_str), Some("TSK-8"));
        walk.keys("<");
        assert_eq!((walk.app.address(), walk.way().last().map(String::as_str)), ("/p/lantern/f/FEA-9", Some("Tasks")));
    });
}

#[test]
fn a_finished_task_says_so_and_how_it_was_finished() {
    let world = support::lantern();
    support::at_both(&world, |walk| {
        walk.go("/p/lantern/t/TSK-1");
        walk.holds().sees("TSK-1 Carry the list between two devices").sees_no("made in loop");
        assert!(walk.lines().join(" ").contains("between two devices · finished"), "{}", walk.text());
        walk.keys("2").holds();
        walk.sees("A Task of FEA-13.").sees("Made in loop LOOP-1, which");
        walk.keys("<");
        walk.keys("4").holds();
        walk.sees("How it was finished:").sees("The list is carried; one more Task");
        walk.keys("<3").holds();
        walk.sees("The Tasks of FEA-13: this one is marked.").sees("▸ TSK-1").sees("TSK-2").sees("TSK-11");
        walk.keys("<5");
        assert_eq!(walk.app.address(), "/p/lantern/history?thing=TSK-1");
    });
}
