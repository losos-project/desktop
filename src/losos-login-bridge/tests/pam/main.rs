//! The PAM module's judgement, with the login screen, homed and LosOS Login
//! stood in for.

mod answers;
mod out_of_reach;

use std::cell::RefCell;

use losos_login_bridge::{
    homed::{Known, Record},
    join::{Gateway, Joined, BOX_ADMINS},
    login::{Outcome, Person},
    pam::{decide, Conversation, Decision, Homes},
    Error,
};

fn joined() -> Joined {
    Joined {
        host: "mattbox.local".into(),
        certificate: String::new(),
        public_name: None,
        gateway: Gateway {
            name: "office-1".into(),
            url: "http://gw.local:8443".into(),
            cluster: Some("office".into()),
        },
        realm: "office".into(),
        admin_groups: vec![BOX_ADMINS.into()],
        joined_by: "matus".into(),
        joined_at: 1,
    }
}

fn ada() -> Person {
    Person {
        name: "ada".into(),
        display_name: "Ada Lovelace".into(),
        email: None,
        groups: vec![BOX_ADMINS.into()],
    }
}

fn home(realm: Option<&str>) -> Known {
    Known::Home(Record {
        realm: realm.map(str::to_owned),
        real_name: Some("Ada Lovelace".into()),
        email: None,
        member_of: vec!["wheel".into()],
        locked: false,
    })
}

#[derive(Default)]
struct Screen {
    user: &'static str,
    answers: Vec<&'static str>,
    told: Vec<String>,
}

impl Conversation for Screen {
    fn user(&mut self) -> Option<String> {
        Some(self.user.into())
    }
    fn password(&mut self) -> Option<String> {
        Some("new-secret".into())
    }
    fn ask(&mut self, _prompt: &str, _shown: bool) -> Option<String> {
        (!self.answers.is_empty()).then(|| self.answers.remove(0).into())
    }
    fn tell(&mut self, message: &str, _error: bool) {
        self.told.push(message.into());
    }
}

#[derive(Default)]
struct FakeHomes {
    known: Option<Known>,
    password: &'static str,
    done: RefCell<Vec<String>>,
}

impl Homes for FakeHomes {
    fn lookup(&self, _user: &str) -> Known {
        self.known.clone().unwrap_or(Known::Nobody)
    }
    fn create(&self, person: &Person, _j: &Joined, password: &str) -> Result<(), Error> {
        self.done
            .borrow_mut()
            .push(format!("create {} {password}", person.name));
        Ok(())
    }
    fn update(&self, _r: &Record, person: &Person, _j: &Joined) -> Result<(), Error> {
        self.done
            .borrow_mut()
            .push(format!("update {}", person.name));
        Ok(())
    }
    fn authenticate(&self, _user: &str, password: &str) -> bool {
        password == self.password
    }
    fn passwd(&self, user: &str, old: &str, new: &str) -> Result<(), Error> {
        if old != self.password {
            return Err(Error::new("wrong"));
        }
        self.done
            .borrow_mut()
            .push(format!("passwd {user} {old} {new}"));
        Ok(())
    }
}

fn run(
    joined: Option<&Joined>,
    screen: &mut Screen,
    homes: &FakeHomes,
    outcome: &Outcome,
) -> Decision {
    let mut ask =
        |_: &Joined, _: &str, _: &str, _: &mut dyn FnMut(&str) -> Option<String>| outcome.clone();
    decide(joined, screen, homes, &mut ask)
}
