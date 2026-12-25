//! A response built by hand, as an edge's resolved sends it, and what is read from it.

use super::*;

fn labels(out: &mut Vec<u8>, name: &str) {
    for label in name.split('.') {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
}

fn record(out: &mut Vec<u8>, owner: &[u8], kind: u16, data: &[u8]) {
    out.extend_from_slice(owner);
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&[0x80, 1, 0, 0, 0, 120]);
    out.extend_from_slice(&(data.len() as u16).to_be_bytes());
    out.extend_from_slice(data);
}

/// What an edge's resolved answers: the PTR, then the SRV, TXT and A
/// as additional records, the instance by a compression pointer.
fn response() -> Vec<u8> {
    let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 3];
    let service_at = p.len();
    let mut service = Vec::new();
    labels(&mut service, SERVICE);
    let mut instance = vec![4];
    instance.extend_from_slice(b"Gate");
    instance.extend_from_slice(&[0xc0, service_at as u8]);
    // The PTR's owner is written out, the rest point back at it.
    p.extend_from_slice(&service);
    p.extend_from_slice(&PTR.to_be_bytes());
    p.extend_from_slice(&[0, 1, 0, 0, 0, 120]);
    p.extend_from_slice(&(instance.len() as u16).to_be_bytes());
    let instance_at = p.len();
    p.extend_from_slice(&instance);
    let owner = [0xc0, instance_at as u8];
    let mut srv = vec![0, 0, 0, 0, 0x20, 0xfb];
    labels(&mut srv, "gate.local");
    record(&mut p, &owner, SRV, &srv);
    let mut txt = Vec::new();
    for s in ["url=https://gate.example", "tunnel=gate.example:7843"] {
        txt.push(s.len() as u8);
        txt.extend_from_slice(s.as_bytes());
    }
    record(&mut p, &owner, TXT, &txt);
    let mut host = Vec::new();
    labels(&mut host, "gate.local");
    record(&mut p, &host, A, &[192, 168, 1, 7]);
    p
}

#[test]
fn asks_for_the_service() {
    let q = query();
    assert_eq!(&q[4..6], &[0, 1]);
    assert_eq!(&q[13..24], b"_losos-edge");
    assert_eq!(&q[q.len() - 4..], &[0, 12, 0x80, 1]);
}

#[test]
fn reads_an_edge_out_of_its_answer() {
    let mut answers = Answers::default();
    answers.read(&response());
    let adverts = answers.adverts();
    assert_eq!(adverts.len(), 1);
    let a = &adverts[0];
    assert_eq!(a.name, "Gate");
    assert_eq!(a.host, "gate.local");
    assert_eq!(a.address, "192.168.1.7");
    assert_eq!(a.port, 8443);
    assert_eq!(a.url.as_deref(), Some("https://gate.example"));
    assert_eq!(a.tunnel.as_deref(), Some("gate.example:7843"));
}

#[test]
fn ignores_questions_and_garbage() {
    let mut answers = Answers::default();
    answers.read(&query());
    answers.read(&[0xff; 40]);
    let mut cut = response();
    cut.truncate(cut.len() - 3);
    answers.read(&cut);
    assert!(answers.adverts().is_empty());
}

#[test]
fn a_pointer_loop_ends() {
    let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    p.extend_from_slice(&[0xc0, 12]);
    assert!(name(&p, 12).is_none());
}
