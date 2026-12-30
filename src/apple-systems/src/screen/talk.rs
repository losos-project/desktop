//! What the window and the system behind it tell each other.

use std::{
    io::Write as _,
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
    thread,
};

use smithay_client_toolkit::reexports::calloop::{EventLoop, channel};

use super::Screen;
use crate::panel::{Input, Picture, Said};

/// What the thread that listens to the system tells the window.
enum News {
    Picture,
    Power(bool),
    Ended,
}

impl Screen {
    /// Reads what the system says in a thread of its own.
    pub(super) fn listen(
        served: &UnixStream,
        newest: &Arc<Mutex<Option<Picture>>>,
        events: &EventLoop<Self>,
    ) -> Result<(), String> {
        let (tell, told) = channel::channel();
        events
            .handle()
            .insert_source(told, |event, (), screen: &mut Self| {
                if let channel::Event::Msg(news) = event {
                    screen.hear(&news);
                }
            })
            .map_err(|error| error.to_string())?;
        let mut served = served.try_clone().map_err(|error| error.to_string())?;
        let newest = Arc::clone(newest);
        thread::spawn(move || {
            loop {
                let news = match Said::read(&mut served) {
                    Ok(Said::Power(is_on)) => News::Power(is_on),
                    Ok(Said::Shows(picture)) => {
                        if let Ok(mut newest) = newest.lock() {
                            *newest = Some(picture);
                        }
                        News::Picture
                    }
                    Err(_) => News::Ended,
                };
                let is_over = matches!(news, News::Ended);
                if tell.send(news).is_err() || is_over {
                    return;
                }
            }
        });
        Ok(())
    }

    fn hear(&mut self, news: &News) {
        match news {
            News::Picture => self.draw(),
            News::Power(is_on) => {
                self.is_on = *is_on;
                self.redraw();
            }
            News::Ended => self.is_over = true,
        }
    }

    /// Tells the system what the person did. One that is gone ends the
    /// window by itself.
    pub(super) fn say(&mut self, input: Input) {
        let _ = self.system.write_all(&input.bytes());
    }

    /// The side button, which wakes a screen that is off.
    pub(super) fn wake(&mut self) {
        self.say(Input::Side(true));
        self.say(Input::Side(false));
    }
}
