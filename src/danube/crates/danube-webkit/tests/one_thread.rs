//! Which thread may use GLib's main loop. One test, since the first thread
//! that uses it is the only one for as long as the process runs.

use std::thread;

use danube_webkit::{idle_add, timeout_add, MainLoop};

#[test]
fn only_the_first_thread_runs_the_loop_and_any_may_give_it_work() {
    let main_loop = MainLoop::new();
    assert!(thread::spawn(|| drop(MainLoop::new())).join().is_err());
    assert!(thread::spawn(|| timeout_add(1, || false)).join().is_err());

    let (tell, told) = std::sync::mpsc::channel();
    thread::spawn(move || {
        idle_add(move || {
            tell.send(thread::current().id()).unwrap();
            false
        });
    })
    .join()
    .unwrap();
    let quit = main_loop.clone();
    timeout_add(50, move || {
        quit.quit();
        false
    });
    main_loop.run();
    assert_eq!(told.recv().unwrap(), thread::current().id());
}
