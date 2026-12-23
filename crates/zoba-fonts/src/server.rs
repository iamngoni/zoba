//
//  Zoba
//  server.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A little web server for tests, in the place of Google.

#![allow(clippy::unwrap_used, reason = "a helper that breaks fails its test")]

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use serde_json::json;

use crate::Site;

/// A font with a few icons in it, 6 KB.
pub(crate) const FONT: &[u8] = include_bytes!("../../zoba-draw/assets/test/symbols.ttf");

type Pages = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;

pub(crate) struct Server {
    pub address: String,
    pages: Pages,
    /// Every address that was asked for.
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            pages: Pages::default(),
            asked: Arc::default(),
        };
        let (pages, asked) = (server.pages.clone(), server.asked.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (pages, asked) = (pages.clone(), asked.clone());
                thread::spawn(move || answer(stream, &pages, &asked));
            }
        });
        server
    }

    pub fn site(&self) -> Site {
        Site {
            list: format!("{}/list", self.address),
            family: format!("{}/family", self.address),
        }
    }

    pub fn put(&self, path: &str, status: u16, page: &[u8]) {
        let mut pages = self.pages.lock().unwrap();
        pages.insert(path.to_owned(), (status, page.to_vec()));
    }

    /// Offers a family with these files, as Google does.
    pub fn offer(&self, name: &str, files: &[&str]) {
        let refs: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(at, file)| {
                let path = format!("/file/{}/{at}", name.replace(' ', ""));
                self.put(&path, 200, FONT);
                json!({"filename": file, "url": format!("{}{path}", self.address)})
            })
            .collect();
        let answer = json!({"zipName": "x.zip", "manifest": {"fileRefs": refs, "files": [
            {"filename": "OFL.txt", "contents": "Free to use"},
            {"filename": "README.txt", "contents": "Read this"},
        ]}});
        let path = format!("/family?family={}", name.replace(' ', "%20"));
        self.put(&path, 200, format!(")]}}'\n{answer}").as_bytes());
    }

    /// How often an address that starts like this was asked for.
    pub fn times(&self, path: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|own| own.starts_with(path)).count()
    }
}

fn answer(mut stream: TcpStream, pages: &Pages, asked: &Mutex<Vec<String>>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let Some(Ok(first)) = lines.next() else {
        return;
    };
    for line in lines {
        if line.is_ok_and(|line| line.is_empty()) {
            break;
        }
    }
    let path = first.split(' ').nth(1).unwrap_or_default().to_owned();
    let (status, page) = pages
        .lock()
        .unwrap()
        .get(&path)
        .cloned()
        .unwrap_or((404, Vec::new()));
    asked.lock().unwrap().push(path);
    let head = format!(
        "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    // Whoever asked may have gone.
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&page));
}
