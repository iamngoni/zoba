//
//  Zoba
//  door_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for agents that come in, ask for things and leave.

use std::{io::BufReader, net::Shutdown, sync::mpsc::channel};

use serde_json::{Value as Json, json};
use zoba_doc::testing::map;
use zoba_engine::Author;

use super::*;
use crate::{
    testing::{HOME, Office, screen},
    wire::{Answer, Said},
};

/// An agent's side that says exactly what a test wants.
struct Caller {
    to: Stream,
    from: BufReader<Stream>,
}

impl Caller {
    fn come(door: &Door) -> Self {
        let to = Stream::connect(door.path()).unwrap();
        to.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let from = BufReader::new(to.try_clone().unwrap());
        Self { to, from }
    }

    fn named(door: &Door, name: &str, folder: &Path) -> Self {
        let mut caller = Self::come(door);
        let welcome: Welcome = caller.greet(VERSION, name, folder).unwrap();
        assert_eq!((welcome.zoba, &*welcome.release), (VERSION, RELEASE));
        caller
    }

    fn greet(&mut self, zoba: u32, name: &str, folder: &Path) -> Option<Welcome> {
        let hello = Hello {
            zoba,
            release: RELEASE.to_owned(),
            name: name.to_owned(),
            folder: Some(folder.to_owned()),
            ..Hello::default()
        };
        say(&mut self.to, &hello).unwrap();
        hear(&mut self.from).unwrap()
    }

    #[expect(clippy::needless_pass_by_value, reason = "it reads better in a test")]
    fn ask(&mut self, id: u64, tool: &str, args: Json) {
        let call = Call {
            id,
            tool: tool.to_owned(),
            args: map(&args),
        };
        say(&mut self.to, &call).unwrap();
    }

    fn hear(&mut self) -> Option<Word> {
        hear(&mut self.from).unwrap()
    }

    /// The next answer, with the number of the call.
    fn answer(&mut self) -> (u64, Answer) {
        loop {
            match self.hear().expect("an answer") {
                Word::Done(id, answer) => return (id, answer),
                Word::Begun(_) => {}
                Word::Closing(id) => panic!("{id} came too late"),
            }
        }
    }
}

fn open() -> (Office, Door) {
    let office = Office::new();
    office.add(HOME, &[screen()]);
    let door = Door::open(&office.desk, office.desk.engine().places()).unwrap();
    (office, door)
}

fn words(answer: &Answer) -> String {
    let texts = answer.parts.iter().map(|part| match part {
        Said::Text(text) => text.as_str(),
        Said::Picture { .. } => "[picture]",
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// Waits for something that happens on another thread.
fn until(what: &str, done: impl Fn() -> bool) {
    let since = Instant::now();
    while !done() {
        assert!(since.elapsed() < Duration::from_secs(20), "{what}");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn an_agent_comes_in_and_works() {
    let (office, door) = open();
    let project = office.at("");
    let mut claude = Caller::named(&door, "Claude", &project);
    claude.ask(
        1,
        "edit",
        json!({"file": HOME, "code": "update('Rent', {text: 'Gas'})"}),
    );
    assert_eq!(claude.hear(), Some(Word::Begun(1)));
    let (id, answer) = claude.answer();
    assert_eq!((id, answer.is_error), (1, false), "{}", words(&answer));
    claude.ask(9, "read", json!({"file": HOME, "layers": ["Rent"]}));
    let (id, answer) = claude.answer();
    assert_eq!(id, 9);
    assert!(
        words(&answer).contains(r#""text":"Gas""#),
        "{}",
        words(&answer)
    );
    // Paths are looked for in the folder it works in.
    claude.ask(2, "files", json!({"action": "new", "file": "new"}));
    claude.answer();
    assert!(office.at("new.zob").is_file());
    claude.ask(3, "screenshot", json!({"file": HOME, "layers": ["Home"]}));
    let (_, answer) = claude.answer();
    assert!(words(&answer).contains("[picture]"), "{}", words(&answer));
    claude.ask(4, "nonsense", json!({}));
    assert!(claude.answer().1.is_error);
}

#[test]
fn an_agent_is_there_until_it_leaves() {
    let (office, door) = open();
    let names = || {
        let agents = office.desk.engine().agents();
        agents.iter().map(Author::to_string).collect::<Vec<_>>()
    };
    let claude = Caller::named(&door, "Claude", &office.at(""));
    // They are welcomed before they sit down, and whoever sits down first has
    // the name without a number.
    until("the first is there", || names() == ["Claude"]);
    let mut second = Caller::named(&door, "Claude", &office.at(""));
    until("both are there", || names() == ["Claude", "Claude 2"]);
    drop(claude);
    until("the first has left", || names() == ["Claude 2"]);
    // One that says something that makes no sense has to go too.
    second.to.write_all_line("GET / HTTP/1.1");
    assert_eq!(second.hear(), None);
    until("nobody is there", || names().is_empty());
}

#[test]
fn it_waits_until_nobody_needs_it() {
    let (office, door) = open();
    let idle = Duration::from_millis(40);
    let claude = Caller::named(&door, "Claude", &office.at(""));
    let leaving = thread::spawn(move || {
        thread::sleep(Duration::from_millis(80));
        drop(claude);
        Instant::now()
    });
    door.wait(Some(idle));
    let waited = Instant::now();
    assert!(waited > leaving.join().unwrap() + idle / 2, "too early");
    // It goes on for as long as it takes when nobody says how long.
    let stop = door.stopper();
    let stopping = thread::spawn(move || {
        thread::sleep(Duration::from_millis(40));
        stop();
    });
    door.wait(None);
    stopping.join().unwrap();
}

#[test]
fn a_window_that_opens_asks_the_one_without_to_stop() {
    let office = Office::new();
    let places = office.desk.engine().places();
    assert_eq!(Door::ask_to_stop(places).unwrap(), None);
    let door = Door::open(&office.desk, places).unwrap();
    assert_eq!(Door::ask_to_stop(places).unwrap(), Some(Asked::Stops));
    door.wait(None);
    // It isn't an agent, so nobody saw it.
    assert_eq!(office.desk.engine().agents(), []);
    door.open_with(|_| panic!("nobody handed anything over"));
    assert_eq!(Door::ask_to_stop(places).unwrap(), Some(Asked::Stays));
}

#[test]
fn designs_are_handed_over_to_a_window() {
    let office = Office::new();
    let places = office.desk.engine().places();
    let designs = || vec![office.at("a.zob"), office.at("b.zob")];
    assert!(
        !Door::hand_over(places, designs()).unwrap(),
        "nobody is there"
    );
    let door = Door::open(&office.desk, places).unwrap();
    assert!(
        !Door::hand_over(places, designs()).unwrap(),
        "it has no window"
    );
    let (tell, told) = channel();
    door.open_with(move |designs| tell.send(designs).unwrap());
    door.open_with(|_| panic!("there is a window already"));
    assert!(Door::hand_over(places, designs()).unwrap());
    assert_eq!(told.recv().unwrap(), designs());
    assert!(Door::hand_over(places, Vec::new()).unwrap());
    assert_eq!(told.recv().unwrap(), Vec::<PathBuf>::new());
    assert_eq!(format!("{:?}", door.inside.window.get().unwrap()), "Opener");
    // It isn't an agent, and nobody has to stop.
    assert_eq!(office.desk.engine().agents(), []);
    assert!(!lock(&door.inside.people).is_to_stop);
}

/// Says something that isn't JSON.
trait Raw {
    fn write_all_line(&mut self, text: &str);
}

impl Raw for Stream {
    fn write_all_line(&mut self, text: &str) {
        io::Write::write_all(self, format!("{text}\n").as_bytes()).unwrap();
    }
}

#[test]
fn whoever_talks_in_another_way_is_told_so() {
    let (office, door) = open();
    let mut newer = Caller::come(&door);
    let welcome = newer.greet(VERSION + 1, "Claude", &office.at(""));
    assert_eq!(welcome.unwrap().zoba, VERSION);
    assert_eq!(newer.hear(), None);
    // And one that leaves without a word disturbs nobody.
    let silent = Caller::come(&door);
    silent.to.shutdown(Shutdown::Write).unwrap();
    door.wait(Some(Duration::ZERO));
    assert_eq!(office.desk.engine().agents(), []);
}

#[test]
fn a_quick_call_overtakes_a_slow_one() {
    let (office, door) = open();
    let mut claude = Caller::named(&door, "Claude", &office.at(""));
    let slow = "const end = performance.now() + 400; while (performance.now() < end);";
    let slow = if cfg!(debug_assertions) {
        "let n = 0; while (n < 3e6) n++"
    } else {
        slow
    };
    claude.ask(1, "edit", json!({"file": HOME, "code": slow}));
    claude.ask(2, "files", json!({}));
    let ids = [claude.answer().0, claude.answer().0];
    assert_eq!(ids, [2, 1]);
}

#[test]
fn a_mistake_in_a_tool_is_only_an_answer() {
    let (office, _door) = open();
    let agent = office.agent("Claude");
    let panics = |panic: Box<dyn Any + Send>| super::words(&*panic).to_owned();
    assert_eq!(panics(Box::new("one")), "one");
    assert_eq!(panics(Box::new("two".to_owned())), "two");
    assert_eq!(panics(Box::new(3)), "it didn't say why");
    let reply = guarded(|| panic!("the paint is wet"));
    assert!(reply.is_error);
    assert!(
        reply.words().contains("the paint is wet"),
        "{}",
        reply.words()
    );
    assert!(!answer(&agent, "files", map(&json!({}))).is_error);
}

#[test]
fn closing_waits_for_what_is_being_done() {
    let (office, door) = open();
    let project = office.at("");
    let mut claude = Caller::named(&door, "Claude", &project);
    let code = "let n = 0; while (n < 1e7) n++; update('Rent', {text: 'Gas'})";
    claude.ask(1, "edit", json!({"file": HOME, "code": code}));
    let inside = Arc::clone(&door.inside);
    until("it has begun", || lock(&inside.people).calls == 1);
    let path = door.path().to_owned();
    let (tell, told) = channel();
    let closing = thread::spawn(move || {
        drop(door);
        tell.send(()).unwrap();
    });
    until("it is closing", || inside.is_closing.load(Ordering::SeqCst));
    // What comes now is too late, and what was asked before gets done.
    claude.ask(2, "edit", json!({"file": HOME, "code": "remove('Rent')"}));
    let mut said = [claude.hear(), claude.hear(), claude.hear()].map(Option::unwrap);
    said.sort_by_key(Word::id);
    assert_eq!((&said[0], &said[2]), (&Word::Begun(1), &Word::Closing(2)));
    assert!(matches!(&said[1], Word::Done(1, answer) if !answer.is_error));
    assert_eq!(claude.hear(), None, "the line was cut");
    told.recv_timeout(Duration::from_secs(20)).unwrap();
    closing.join().unwrap();
    assert!(Stream::connect(&path).is_err());
    assert!(Work::begin(&inside).is_none());
}

#[cfg(unix)]
#[test]
fn a_door_takes_the_place_of_one_that_was_left() {
    use std::{fs, os::unix::fs::PermissionsExt as _};
    let office = Office::new();
    let places = office.desk.engine().places().clone();
    let path = way_in(&places.data).unwrap();
    // Zoba was killed, and its socket is still there.
    drop(Listener::bind(&path).unwrap());
    assert!(path.exists());
    let door = Door::open(&office.desk, &places).unwrap();
    Caller::named(&door, "Claude", &office.at(""));
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    drop(door);
    fs::create_dir(&path).unwrap();
    let error = Door::open(&office.desk, &places).unwrap_err();
    assert!(!error.to_string().is_empty());
    fs::remove_dir(&path).unwrap();
}

#[cfg(unix)]
#[test]
fn it_closes_even_when_its_socket_was_deleted() {
    let (office, door) = open();
    std::fs::remove_file(door.path()).unwrap();
    assert!(Stream::connect(door.path()).is_err());
    drop(door);
    drop(office);
}
