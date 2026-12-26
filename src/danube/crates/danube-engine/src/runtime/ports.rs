//! Ports (chrome.runtime.connect and chrome.tabs.connect): offered, taken,
//! posted to and closed.

use serde_json::{json, Value};

use super::background::Queued;
use super::{Context, Engine, Runtime, TabId};

pub(super) struct Port {
    pub(super) creator: String,
    pub(super) offered: Vec<String>,
    /// Contexts asked to accept that have not answered.
    outstanding: usize,
}

impl Runtime {
    pub(super) fn connect(
        &mut self,
        e: &Engine,
        context: &Context,
        name: String,
        tab: Option<TabId>,
        frame_id: Option<u32>,
    ) -> u64 {
        let port = self.next_port;
        self.next_port += 1;
        self.ports.insert(
            port,
            Port {
                creator: context.token.clone(),
                offered: Vec::new(),
                outstanding: 0,
            },
        );
        let sender = self.sender_json(context, e);
        let targets = match tab {
            Some(tab) => self.tab_contexts(&context.ext, tab, frame_id),
            None => self.extension_contexts(&context.ext, &context.token),
        };
        if targets.is_empty() && tab.is_none() {
            if let Some(loaded) = self.loaded_mut(&context.ext) {
                if loaded.background.is_some() && !loaded.ready {
                    loaded.queued.push(Queued::Connect { port, name, sender });
                    return port;
                }
            }
        }
        self.offer_port(port, &name, &sender, targets);
        port
    }

    /// Offers port `port` to `targets`; those with an onConnect listener
    /// take it, and the creator hears when none did.
    pub(super) fn offer_port(
        &mut self,
        port: u64,
        name: &str,
        sender: &Value,
        targets: Vec<Context>,
    ) {
        if targets.is_empty() {
            self.nobody_accepted(port);
            return;
        }
        // Everything offered the port hears what the creator posts until it
        // says it did not take it: a context gets its deliveries in order,
        // so the connect is there before the first message, and one with
        // no such port ignores the message.
        if let Some(p) = self.ports.get_mut(&port) {
            p.outstanding = targets.len();
            p.offered = targets.iter().map(|c| c.token.clone()).collect();
        }
        for context in targets {
            let item = json!({"t": "connect", "port": port, "name": name, "sender": sender});
            let token = context.token.clone();
            self.deliver(
                &context.token,
                item,
                Some(Box::new(move |rt, _, result| {
                    let accepted = result
                        .ok()
                        .and_then(|v| v["accepted"].as_bool())
                        .unwrap_or(false);
                    let Some(p) = rt.ports.get_mut(&port) else {
                        return;
                    };
                    p.outstanding = p.outstanding.saturating_sub(1);
                    if !accepted {
                        p.offered.retain(|t| *t != token);
                    }
                    if p.outstanding == 0 && p.offered.is_empty() {
                        rt.nobody_accepted(port);
                    }
                })),
            );
        }
    }

    fn nobody_accepted(&mut self, port: u64) {
        let Some(p) = self.ports.remove(&port) else {
            return;
        };
        if self.contexts.contains_key(&p.creator) {
            self.deliver(&p.creator, json!({"t": "disconnect", "port": port}), None);
        }
    }

    pub(super) fn port_post(&mut self, port: u64, from: &str, message: &Value) {
        let Some(p) = self.ports.get(&port) else {
            return;
        };
        if p.creator != from && !p.offered.iter().any(|t| t == from) {
            return;
        }
        let item = json!({"t": "portmsg", "port": port, "msg": message});
        let targets: Vec<String> = if p.creator == from {
            p.offered.clone()
        } else {
            vec![p.creator.clone()]
        };
        for token in targets {
            if self.contexts.contains_key(&token) {
                self.deliver(&token, item.clone(), None);
            }
        }
    }

    /// `from` left port `port`: the other side hears when it is alone.
    pub(super) fn disconnect(&mut self, port: u64, from: &str) {
        let Some(p) = self.ports.get_mut(&port) else {
            return;
        };
        if p.creator != from && !p.offered.iter().any(|t| t == from) {
            return;
        }
        let item = json!({"t": "disconnect", "port": port});
        let tell: Vec<String> = if p.creator == from {
            let all = p.offered.clone();
            self.ports.remove(&port);
            all
        } else {
            p.offered.retain(|t| t != from);
            if p.offered.is_empty() && p.outstanding == 0 {
                let creator = p.creator.clone();
                self.ports.remove(&port);
                vec![creator]
            } else {
                Vec::new()
            }
        };
        for token in tell {
            if self.contexts.contains_key(&token) {
                self.deliver(&token, item.clone(), None);
            }
        }
    }
}
