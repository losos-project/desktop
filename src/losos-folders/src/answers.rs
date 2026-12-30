//! What the person said about each app and folder, and the asking.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::caller::Caller;
use crate::place::{Answer, Desk, Key, Place};
use losos_asking::AppId;

#[derive(Default)]
struct State {
    said: HashMap<Key, Answer>,
    /// The running copies of an app that got no answer. They are not to ask
    /// again; the app's next start is.
    unanswered: HashSet<(Key, String)>,
    open: HashMap<Key, Question>,
    /// How many questions there have been.
    questions: u64,
    /// The apps that have a dialog up. An app has one at a time.
    shown: HashSet<AppId>,
}

/// A question that is open.
struct Question {
    number: u64,
    /// The threads that wait for its answer.
    waiting: usize,
}

pub struct Answers {
    desk: Box<dyn Desk>,
    state: Mutex<State>,
    changed: Condvar,
}

impl State {
    /// Whether nobody waits for the answer about `key` any more.
    fn is_over(&self, key: &Key) -> bool {
        self.open
            .get(key)
            .is_none_or(|question| question.waiting == 0)
    }
}

impl Answers {
    #[must_use]
    pub fn new(desk: impl Desk) -> Arc<Self> {
        Arc::new(Self {
            desk: Box::new(desk),
            state: Mutex::default(),
            changed: Condvar::new(),
        })
    }

    /// What the person said, if they were asked since this program started.
    #[must_use]
    pub fn known(&self, place: &Place) -> Option<bool> {
        self.lock().said.get(&place.key())?.allows(place)
    }

    /// Whether `caller` may have `place`. It waits for the person if need be.
    #[must_use]
    pub fn settle(self: &Arc<Self>, place: &Place, caller: Caller) -> bool {
        let key = place.key();
        if let Some(yes) = self.known(place) {
            return yes;
        }
        let Some(instance) = caller.instance_of(&place.app) else {
            return false;
        };
        let mine = (key.clone(), instance);
        let mut state = self.lock();
        loop {
            let said = state.said.get(&key);
            if let Some(yes) = said.and_then(|said| said.allows(place)) {
                return yes;
            }
            if state.unanswered.contains(&mine) {
                return false;
            }
            if !state.open.contains_key(&key) {
                state.questions += 1;
                let (answers, place, mine) = (Arc::clone(self), place.clone(), mine.clone());
                let ask = move || answers.find_out(&place, mine);
                if thread::Builder::new().spawn(ask).is_err() {
                    return false;
                }
            }
            let number = state.questions;
            let question = state.open.entry(key.clone());
            let question = question.or_insert(Question { number, waiting: 0 });
            question.waiting += 1;
            let number = question.number;
            state = self.wait(state);
            if let Some(question) = state.open.get_mut(&key) {
                question.waiting -= usize::from(question.number == number);
            }
            if caller.is_leaving() {
                return false;
            }
        }
    }

    /// Takes over what the permission store now says of `folder`: each app's
    /// answer, and none for an app that is to be asked again.
    pub fn replace(&self, folder: &str, said: &HashMap<String, Answer>) {
        let mut state = self.lock();
        state
            .said
            .retain(|(app, at), answer| match said.get(app.as_str()) {
                _ if at != folder => true,
                Some(&now) => {
                    *answer = now;
                    true
                }
                None => false,
            });
    }

    fn find_out(&self, place: &Place, asker: (Key, String)) {
        let kept = self.desk.kept(place);
        let answer = kept
            .filter(|kept| kept.allows(place).is_some())
            .or_else(|| self.ask(place));
        let mut state = self.lock();
        // Nobody is left to hear a question that was withdrawn.
        let is_over = state
            .open
            .remove(&asker.0)
            .is_none_or(|question| question.waiting == 0);
        match answer {
            Some(answer) => drop(state.said.insert(asker.0, answer)),
            None if is_over => {}
            None => drop(state.unanswered.insert(asker)),
        }
        drop(state);
        self.changed.notify_all();
    }

    /// Asks the person, once the app's other dialogs are done.
    fn ask(&self, place: &Place) -> Option<Answer> {
        let key = place.key();
        let is_over = || self.lock().is_over(&key);
        let mut state = self.lock();
        while !state.shown.insert(place.app.clone()) {
            state = self.wait(state);
            if state.is_over(&key) {
                return None;
            }
        }
        drop(state);
        let answer = self.desk.ask(place, &is_over);
        if let Some(answer) = answer {
            self.desk.keep(place, answer);
        }
        self.lock().shown.remove(&place.app);
        self.changed.notify_all();
        answer
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Until something is answered, and never long: a program that waits here
    /// may have been killed.
    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait_timeout(state, Duration::from_secs(1))
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}
