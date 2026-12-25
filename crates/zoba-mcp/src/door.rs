//
//  Zoba
//  door.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where agents come in.
//!
//! Every agent has a thread that listens to it, and every call one that does
//! the work. So agents never wait for each other, and neither does the
//! window.

use std::{
    any::Any,
    collections::HashMap,
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use zoba_engine::Places;
use zoba_file::JsonMap;

use crate::{
    Agent, Desk, Reply,
    desk::lock,
    socket::{self, Listener, Stream, way_in},
    wire::{Call, Hello, RELEASE, VERSION, Welcome, Word, hear, is_away, say},
};

/// How long somebody who comes in may take to say who they are.
const TO_SAY_HELLO: Duration = Duration::from_secs(10);

/// How often to look whether pictures are still being made.
const TO_LOOK: Duration = Duration::from_millis(500);

/// How long calls get to finish when the door closes.
const TO_FINISH: Duration = Duration::from_secs(15);

/// How much room a call has for what calls what. Deep designs need more than
/// a thread usually has.
const STACK: usize = 16 << 20;

/// Lets agents in to a desk. When this is dropped nobody can come in any
/// more, and those inside are shown out once what they asked for is done. So
/// drop it before the engine is shut down.
#[derive(Debug)]
pub struct Door {
    path: PathBuf,
    inside: Arc<Inside>,
    listening: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct Inside {
    desk: Desk,
    /// What opens designs, if there is a window for them.
    window: OnceLock<Opener>,
    is_closing: AtomicBool,
    people: Mutex<People>,
    /// Told whenever any of that changes.
    changed: Condvar,
}

/// What a Zoba does that was asked to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// It saves everything and goes, because nobody sits in front of it.
    Stops,
    /// It goes on, because it has a window. Only the user closes that.
    Stays,
}

/// Something that opens designs.
struct Opener(Box<dyn Fn(Vec<PathBuf>) + Send + Sync>);

impl fmt::Debug for Opener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Opener")
    }
}

#[derive(Debug)]
struct People {
    /// The connections there are.
    lines: HashMap<u64, Stream>,
    /// How many there have been.
    came: u64,
    /// How many calls are being answered.
    calls: usize,
    /// When the last one left, or when the door was opened.
    left: Instant,
    /// Whether Zoba was asked to stop.
    is_to_stop: bool,
}

impl Door {
    /// Opens the door. Only the Zoba that looks after the designs may do
    /// this, because it takes the place of a door that is there already.
    ///
    /// # Errors
    ///
    /// Says why there can't be a socket.
    pub fn open(desk: &Desk, places: &Places) -> io::Result<Self> {
        let path = way_in(&places.data)?;
        // One that is there is from a Zoba that was stopped.
        socket::clear(&path)?;
        let listener = socket::open(&path)?;
        let inside = Arc::new(Inside {
            desk: desk.clone(),
            window: OnceLock::new(),
            is_closing: AtomicBool::new(false),
            people: Mutex::new(People {
                lines: HashMap::new(),
                came: 0,
                calls: 0,
                left: Instant::now(),
                is_to_stop: false,
            }),
            changed: Condvar::new(),
        });
        let own = Arc::clone(&inside);
        let listening = thread::Builder::new()
            .name("door".to_owned())
            .spawn(move || own.listen(&listener))?;
        Ok(Self {
            path,
            inside,
            listening: Some(listening),
        })
    }

    /// Where the socket is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Waits until Zoba is asked to stop, or until nobody has been here for
    /// as long as this.
    pub fn wait(&self, idle: Option<Duration>) {
        let mut people = lock(&self.inside.people);
        while !people.is_to_stop {
            let is_empty = people.lines.is_empty() && people.calls == 0;
            // Pictures that are being made still have to land.
            let is_busy = is_empty && self.inside.desk.easel().is_busy();
            if is_busy {
                people.left = Instant::now();
            }
            let left = idle.filter(|_| is_empty).map(|idle| {
                let left = idle.saturating_sub(people.left.elapsed());
                if is_busy { left.max(TO_LOOK) } else { left }
            });
            people = match left {
                Some(Duration::ZERO) => return,
                Some(left) => {
                    let waited = self.inside.changed.wait_timeout(people, left);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => {
                    let waited = self.inside.changed.wait(people);
                    waited.unwrap_or_else(PoisonError::into_inner)
                }
            };
        }
    }

    /// Something that asks Zoba to stop, from any thread.
    pub fn stopper(&self) -> impl Fn() + Send + Sync + 'static {
        let inside = Arc::clone(&self.inside);
        move || inside.stop()
    }

    /// Has designs opened that another Zoba hands over. They may come on any
    /// thread, and none at all means that somebody only wants to see the
    /// window.
    pub fn open_with(&self, open: impl Fn(Vec<PathBuf>) + Send + Sync + 'static) {
        // There is only one window, so the first one stays.
        let _ = self.inside.window.set(Opener(Box::new(open)));
    }

    /// Hands designs over to the Zoba that keeps its things here, when one is
    /// running that has a window. Says whether there was one.
    ///
    /// # Errors
    ///
    /// Says why it can't be reached.
    pub fn hand_over(places: &Places, designs: Vec<PathBuf>) -> io::Result<bool> {
        let hello = Hello {
            open: Some(designs),
            ..Hello::default()
        };
        let welcome = Self::tell(places, hello)?;
        Ok(welcome.is_some_and(|welcome| welcome.opened))
    }

    /// Asks the Zoba that keeps its things here to stop. Says what it does then,
    /// if there is one.
    ///
    /// # Errors
    ///
    /// Says why it can't be asked.
    pub fn ask_to_stop(places: &Places) -> io::Result<Option<Asked>> {
        let hello = Hello {
            stop: true,
            ..Hello::default()
        };
        let welcome = Self::tell(places, hello)?;
        Ok(welcome.map(|welcome| {
            if welcome.window {
                Asked::Stays
            } else {
                Asked::Stops
            }
        }))
    }

    /// Tells the Zoba that is running one thing, if there is any.
    fn tell(places: &Places, hello: Hello) -> io::Result<Option<Welcome>> {
        let mut line = match Stream::connect(&way_in(&places.data)?) {
            Err(error) if is_away(&error) => return Ok(None),
            line => line?,
        };
        line.set_read_timeout(Some(TO_SAY_HELLO))?;
        let hello = Hello {
            zoba: VERSION,
            release: RELEASE.to_owned(),
            name: "Zoba".to_owned(),
            ..hello
        };
        say(&mut line, &hello)?;
        hear(&mut io::BufReader::new(line))
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.inside.is_closing.store(true, Ordering::SeqCst);
        // Whoever listens only looks up when somebody comes in.
        if Stream::connect(&self.path).is_ok()
            && let Some(listening) = self.listening.take()
        {
            let _ = listening.join();
        }
        let _ = socket::clear(&self.path);
        let people = lock(&self.inside.people);
        let waited = self
            .inside
            .changed
            .wait_timeout_while(people, TO_FINISH, |people| people.calls > 0);
        let (people, _) = waited.unwrap_or_else(PoisonError::into_inner);
        for line in people.lines.values() {
            let _ = line.shutdown(std::net::Shutdown::Both);
        }
        drop(people);
        // Nobody is there any more to wait for pictures.
        self.inside.desk.easel().stop();
    }
}

impl Inside {
    fn stop(&self) {
        lock(&self.people).is_to_stop = true;
        self.changed.notify_all();
    }

    fn listen(self: &Arc<Self>, listener: &Listener) {
        loop {
            let line = listener.accept();
            if self.is_closing.load(Ordering::SeqCst) {
                return;
            }
            let own = Arc::clone(self);
            let begun = line.and_then(|line| {
                let line = line.0;
                let thread = thread::Builder::new().name("agent".to_owned());
                // Whoever goes away, or says something that makes no sense,
                // is gone.
                thread.spawn(move || drop(own.let_in(line)))
            });
            if begun.is_err() {
                // There are too many files or threads. Some may end soon.
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// Does what somebody asks until they leave.
    fn let_in(self: &Arc<Self>, line: Stream) -> io::Result<()> {
        line.set_read_timeout(Some(TO_SAY_HELLO))?;
        let mut from = io::BufReader::new(line.try_clone()?);
        let Some(mut hello) = hear::<Hello>(&mut from)? else {
            return Ok(());
        };
        line.set_read_timeout(None)?;
        let _seat = Seat::take(self, line.try_clone()?);
        let to = Arc::new(Mutex::new(line));
        let designs = hello.open.take();
        let is_guest = designs.is_none();
        let window = self.window.get();
        let opened = designs.zip(window).map(|(designs, own)| (own.0)(designs));
        let welcome = Welcome {
            zoba: VERSION,
            release: RELEASE.to_owned(),
            opened: opened.is_some(),
            window: window.is_some(),
        };
        say(&mut *lock(&to), &welcome)?;
        if hello.stop {
            self.stop();
        }
        if hello.stop || !is_guest || hello.zoba != VERSION {
            return Ok(());
        }
        let agent = Arc::new(Agent::new(&self.desk, &hello.name, hello.folder));
        while let Some(call) = hear::<Call>(&mut from)? {
            let Some(work) = Work::begin(self) else {
                say(&mut *lock(&to), &Word::Closing(call.id))?;
                continue;
            };
            say(&mut *lock(&to), &Word::Begun(call.id))?;
            let (agent, to) = (Arc::clone(&agent), Arc::clone(&to));
            let thread = thread::Builder::new()
                .name(format!("{} by {}", call.tool, hello.name))
                .stack_size(STACK);
            thread.spawn(move || {
                let answer = answer(&agent, &call.tool, call.args).into();
                // When they are gone, nobody needs to know.
                let _ = say(&mut *lock(&to), &Word::Done(call.id, answer));
                drop(work);
            })?;
        }
        Ok(())
    }
}

/// Does what a call asks for, whatever happens.
fn answer(agent: &Agent, tool: &str, args: JsonMap) -> Reply {
    guarded(|| agent.call(tool, args))
}

/// Turns a mistake of Zoba's own into an answer, so that it isn't the end of
/// everything else.
fn guarded(work: impl FnOnce() -> Reply) -> Reply {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|panic| {
        Reply::error(format!(
            "Zoba made a mistake of its own while it worked on this: {}. What was changed before \
             is safe. Look at the design with `read` before you go on, and try it another way",
            words(&*panic)
        ))
    })
}

/// What a panic says.
fn words(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("it didn't say why")
}

/// Somebody's place inside, until they leave.
struct Seat {
    inside: Arc<Inside>,
    number: u64,
}

impl Seat {
    fn take(inside: &Arc<Inside>, line: Stream) -> Self {
        let mut people = lock(&inside.people);
        people.came += 1;
        let number = people.came;
        people.lines.insert(number, line);
        drop(people);
        Self {
            inside: Arc::clone(inside),
            number,
        }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut people = lock(&self.inside.people);
        people.lines.remove(&self.number);
        people.left = Instant::now();
        drop(people);
        self.inside.changed.notify_all();
    }
}

/// A call that is being answered.
struct Work(Arc<Inside>);

impl Work {
    /// Begins one, unless the door is closing.
    fn begin(inside: &Arc<Inside>) -> Option<Self> {
        let mut people = lock(&inside.people);
        if inside.is_closing.load(Ordering::SeqCst) {
            return None;
        }
        people.calls += 1;
        drop(people);
        Some(Self(Arc::clone(inside)))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        lock(&self.0.people).calls -= 1;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
