//
//  Zoba
//  pipe_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the pipe agents come in through.

use std::{
    io::{BufRead as _, BufReader},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};

use super::*;

fn anywhere() -> PathBuf {
    named(fastrand::u64(..))
}

/// Both ends of a connection.
fn pair() -> (Line, Line) {
    let path = anywhere();
    let listener = Listener::bind(&path).unwrap();
    let guest = Line::connect(&path).unwrap();
    (listener.accept().unwrap(), guest)
}

#[test]
fn both_hear_what_the_other_says() {
    let (mut host, mut guest) = pair();
    guest.write_all(b"hello\n").unwrap();
    let mut from = BufReader::new(host.try_clone().unwrap());
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    assert_eq!(line, "hello\n");
    host.write_all(b"welcome\n").unwrap();
    host.flush().unwrap();
    let mut from = BufReader::new(guest);
    line.clear();
    from.read_line(&mut line).unwrap();
    assert_eq!(line, "welcome\n");
}

#[test]
fn one_can_talk_while_it_listens() {
    let (mut host, guest) = pair();
    let mut own = guest.try_clone().unwrap();
    let listening = thread::spawn(move || {
        let mut heard = [0; 3];
        own.read_exact(&mut heard).unwrap();
        heard
    });
    // By now it waits, and nothing has been said.
    thread::sleep(Duration::from_millis(50));
    let mut guest = guest;
    guest.write_all(b"one").unwrap();
    let mut heard = [0; 3];
    host.read_exact(&mut heard).unwrap();
    assert_eq!(&heard, b"one");
    host.write_all(b"two").unwrap();
    assert_eq!(&listening.join().unwrap(), b"two");
}

#[test]
fn a_lot_arrives_as_it_was() {
    let (mut host, mut guest) = pair();
    let mut random = fastrand::Rng::with_seed(7);
    let much: Vec<u8> = (0..3_000_000).map(|_| random.u8(..)).collect();
    let own = much.clone();
    let talking = thread::spawn(move || guest.write_all(&own).unwrap());
    let mut heard = Vec::new();
    // What was said before somebody left still arrives.
    host.read_to_end(&mut heard).unwrap();
    talking.join().unwrap();
    assert!(heard == much);
}

#[test]
fn waiting_ends_in_time() {
    let (mut host, mut guest) = pair();
    host.set_read_timeout(Some(Duration::from_millis(40)))
        .unwrap();
    let since = Instant::now();
    let error = host.read(&mut [0; 8]).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(since.elapsed() >= Duration::from_millis(35));
    // Nothing is lost by that.
    guest.write_all(b"late").unwrap();
    let mut heard = [0; 8];
    assert_eq!(host.read(&mut heard).unwrap(), 4);
    assert_eq!(&heard[..4], b"late");
    assert_eq!(host.read(&mut []).unwrap(), 0);
    assert_eq!(host.write(&[]).unwrap(), 0);
}

#[test]
fn hanging_up_wakes_everybody() {
    let (host, guest) = pair();
    let mut own = guest.try_clone().unwrap();
    let listening = thread::spawn(move || own.read(&mut [0; 8]).unwrap());
    let mut other = host.try_clone().unwrap();
    let far = thread::spawn(move || other.read(&mut [0; 8]).unwrap());
    thread::sleep(Duration::from_millis(50));
    guest.shutdown(Shutdown::Both).unwrap();
    assert_eq!(listening.join().unwrap(), 0);
    assert_eq!(far.join().unwrap(), 0);
    let mut guest = guest;
    let error = guest.write(b"more").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    let mut host = host;
    assert!(host.write_all(b"more").is_err());
}

#[test]
fn somebody_who_says_too_much_can_be_cut_off() {
    let (host, guest) = pair();
    let mut own = guest.try_clone().unwrap();
    // Nobody listens, so this has to wait.
    let talking = thread::spawn(move || own.write_all(&vec![1; 1 << 22]).unwrap_err());
    thread::sleep(Duration::from_millis(50));
    guest.shutdown(Shutdown::Both).unwrap();
    assert_eq!(talking.join().unwrap().kind(), io::ErrorKind::BrokenPipe);
    drop(host);
}

#[test]
fn many_come_at_once() {
    let path = anywhere();
    let listener = Listener::bind(&path).unwrap();
    let guests: Vec<_> = (0..16_u8)
        .map(|own| {
            let path = path.clone();
            thread::spawn(move || {
                let mut line = Line::connect(&path).unwrap();
                line.write_all(&[own]).unwrap();
                let mut back = [0];
                line.read_exact(&mut back).unwrap();
                assert_eq!(back[0], own + 100);
            })
        })
        .collect();
    for _ in &guests {
        let mut line = listener.accept().unwrap();
        thread::spawn(move || {
            let mut own = [0];
            line.read_exact(&mut own).unwrap();
            line.write_all(&[own[0] + 100]).unwrap();
            // Whoever leaves first doesn't take the answer along.
        });
    }
    for guest in guests {
        guest.join().unwrap();
    }
}

#[test]
fn there_is_one_door() {
    let path = anywhere();
    let error = Line::connect(&path).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    let listener = Listener::bind(&path).unwrap();
    let since = Instant::now();
    assert!(Listener::bind(&path).is_err());
    assert!(since.elapsed() >= TO_GO);
    // One that opens while the last is closing gets its place.
    let is_gone = AtomicBool::new(false);
    thread::scope(|all| {
        all.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            is_gone.store(true, Ordering::SeqCst);
            drop(listener);
        });
        drop(Listener::bind(&path).unwrap());
        assert!(is_gone.load(Ordering::SeqCst));
    });
    assert_eq!(
        Line::connect(&path).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn somebody_who_waits_too_long_leaves() {
    let path = anywhere();
    let _listener = Listener::bind(&path).unwrap();
    // The first takes the place, and nobody opens another.
    let _first = Line::connect(&path).unwrap();
    let error = Line::connect(&path).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused);
}

#[test]
fn only_the_user_has_any_rights() {
    let path = anywhere();
    let listener = Listener::bind(&path).unwrap();
    let line = Line::connect(&path).unwrap();
    let mine = user().unwrap();
    assert!(mine.starts_with("S-1-5-"), "{mine}");
    assert_eq!(owner(&line.pipe().unwrap()).unwrap(), mine);
    let _first = listener.accept().unwrap();
    // What Windows itself says about it, to a program that comes in.
    let name = path.file_name().unwrap().display();
    let ask = format!(
        "$p = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{name}', 'InOut'); \
         $p.Connect(5000); $p.GetAccessControl().GetSecurityDescriptorSddlForm('All')"
    );
    let said = Command::new("powershell")
        .args(["-NoProfile", "-Command", &ask])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&said.stdout).trim().to_owned();
    // It has short names for some, but the same for the owner and here.
    let mine = said.strip_prefix("O:").and_then(|own| own.split_once("G:"));
    let (mine, rest) = mine.unwrap();
    let rights = rest.split("D:").nth(1).unwrap_or_default();
    assert_eq!(rights, format!("P(A;;FA;;;{mine})"), "{said}");
}
