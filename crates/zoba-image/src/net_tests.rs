//
//  Zoba
//  net_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{
    io::{Read as _, Write as _},
    net::{TcpListener, TcpStream},
    thread,
};

use super::*;

/// A site on this computer that gives the same answer to everybody.
fn site(answer: &str) -> String {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", door.local_addr().unwrap());
    let answer = answer.replace("{here}", &address);
    thread::spawn(move || {
        for guest in door.incoming().take(3) {
            let mut guest: TcpStream = guest.unwrap();
            let mut asked = [0; 2_000];
            let count = guest.read(&mut asked).unwrap();
            assert!(asked[..count].starts_with(b"GET "));
            guest.write_all(answer.as_bytes()).unwrap();
        }
    });
    address
}

#[test]
fn it_fetches_what_somebody_asks_for() {
    let address = site("HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nRent");
    let near = Web::new(Reach::Near);
    assert_eq!(
        near.get(&format!(" {address}/a.txt\n"), 4).unwrap(),
        b"Rent"
    );
    let wrong = near.get(&address, 3).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "what is at 127.0.0.1 is larger than 0 MB"
    );
    let gone = site("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let wrong = near.get(&gone, 10).unwrap_err();
    assert_eq!(wrong.to_string(), "127.0.0.1 answered with 404");
    let nobody = near.get("http://127.0.0.1:9/", 10).unwrap_err();
    assert!(
        nobody
            .to_string()
            .starts_with("127.0.0.1 can't be reached: ")
    );
}

#[test]
fn a_file_cant_have_it_look_around_at_home() {
    let public = Web::new(Reach::Public);
    let address = site("HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nRent");
    let wrong = public.get(&address, 10).unwrap_err();
    assert!(matches!(wrong, CantFetch::NotAnAddress(_)));
    let hidden = public.get(&address.replace("http:", "https:"), 10);
    let hidden = hidden.unwrap_err().to_string();
    assert!(
        hidden.starts_with("127.0.0.1 can't be reached: host not found"),
        "{hidden}"
    );
}

#[test]
fn only_addresses_on_the_web_are_fetched() {
    let near = Web::new(Reach::Near);
    for address in [
        "file:///etc/passwd",
        "bread.png",
        "ftp://a.example/b",
        "",
        "data:image/png",
    ] {
        let wrong = near.get(address, 10).unwrap_err();
        assert!(matches!(wrong, CantFetch::NotAnAddress(_)), "{address}");
    }
    assert!(near.get("https://a b", 10).is_err());
    let long = format!("ftp://{}", "a".repeat(100));
    let wrong = near.get(&long, 10).unwrap_err().to_string();
    assert_eq!(
        wrong.chars().count(),
        80 + "… isn't an address on the web".chars().count()
    );
}

#[test]
fn some_addresses_hold_it_all_themselves() {
    let own = |address: &str| Web::new(Reach::Public).get(address, 100).ok();
    let svg = "data:image/svg+xml;utf8,%3Csvg%3e 100% %zz";
    assert_eq!(own(svg).unwrap(), b"<svg> 100% %zz");
    assert_eq!(
        own("data:image/png;base64,UmV\n udA%3D%3D").unwrap(),
        b"Rent"
    );
    assert_eq!(own("data:image/png;base64,???"), None);
    assert_eq!(own(&format!("data:,{}", "a".repeat(101))), None);
}

#[test]
fn what_is_at_home_is_known() {
    let all = |list: &str| {
        list.split(' ')
            .map(|own| own.parse().unwrap())
            .collect::<Vec<IpAddr>>()
    };
    let near = "127.0.0.1 10.1.2.3 172.16.0.1 192.168.1.1 169.254.169.254 100.64.0.1 0.0.0.0 \
        224.0.0.1 255.255.255.255 198.18.0.1 192.0.2.1 ::1 fe80::1 fd00::1 ::ffff:127.0.0.1 ::";
    assert!(!all(near).into_iter().any(is_public));
    let far = "8.8.8.8 100.128.0.1 172.32.0.1 185.15.59.240 2a02:ec80:300:ed1a::1 ::ffff:8.8.8.8";
    assert!(all(far).into_iter().all(is_public));
}

/// A site that is busy so many times, and says how long to wait.
fn busy(times: usize, after: &str) -> String {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", door.local_addr().unwrap());
    let after = after.to_owned();
    thread::spawn(move || {
        for (turn, guest) in door.incoming().enumerate() {
            let mut guest: TcpStream = guest.unwrap();
            let mut asked = [0; 2_000];
            assert!(guest.read(&mut asked).unwrap() > 0);
            let answer = if turn < times {
                format!(
                    "HTTP/1.1 503 Busy\r\n{after}Content-Length: 0\r\nConnection: close\r\n\r\n"
                )
            } else {
                let answer =
                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nRent";
                answer.to_owned()
            };
            guest.write_all(answer.as_bytes()).unwrap();
        }
    });
    address
}

#[test]
fn a_busy_site_is_asked_again() {
    let near = Web::new(Reach::Near);
    let start = Instant::now();
    assert_eq!(near.get(&busy(1, ""), 10).unwrap(), b"Rent");
    assert!(start.elapsed() >= Duration::from_secs(1));
    // Nobody waits an hour for a picture.
    let start = Instant::now();
    let wrong = near.get(&busy(1, "Retry-After: 3600\r\n"), 10).unwrap_err();
    assert_eq!(wrong.to_string(), "127.0.0.1 answered with 503");
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn how_long_to_wait_is_up_to_the_site() {
    let seconds = |turn, status, after| pause(turn, status, after).map(|own| own.as_secs());
    assert_eq!(seconds(0, 429, Some(30)), Some(30));
    assert_eq!(seconds(1, 429, None), Some(5));
    assert_eq!(seconds(0, 503, Some(0)), Some(1));
    assert_eq!(seconds(2, 503, None), None);
    assert_eq!(seconds(0, 429, Some(u64::MAX)), None);
    assert_eq!(seconds(0, 404, Some(1)), None);
}

#[test]
fn a_shy_site_is_only_asked_so_often() {
    let mut turns = Turns::default();
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(turns.take("a", 2, at(0)), None);
    assert_eq!(turns.take("a", 2, at(20)), None);
    // The first turn counts for a little more than a minute.
    assert_eq!(turns.take("a", 2, at(30)), Some(Duration::from_secs(31)));
    assert_eq!(turns.take("b", 2, at(30)), None);
    assert_eq!(turns.take("a", 2, at(61)), None);
    assert_eq!(turns.take("a", 2, at(62)), Some(Duration::from_secs(19)));
    // Others don't have to wait.
    let near = Web::new(Reach::Near);
    for _ in 0..40 {
        near.wait_for_turn("https://example.org/w/api.php");
    }
}
