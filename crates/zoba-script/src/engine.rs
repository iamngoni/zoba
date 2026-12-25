//
//  Zoba
//  engine.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The thread a sandbox runs JavaScript on.

use std::{
    cell::Cell,
    rc::Rc,
    sync::mpsc::{Receiver, Sender},
    time::Instant,
};

#[cfg(windows)]
use rquickjs::qjs;
use rquickjs::{
    CaughtError, Context, Ctx, Error, Exception, Function, Object, Persistent, Runtime, Value,
    context::{EvalOptions, intrinsic},
    function::Rest,
    promise::MaybePromise,
};
use serde_json::Value as Json;

use crate::{
    Job, Limits, Ran, ScriptError, ScriptErrorKind,
    sandbox::{Message, Order, STACK},
};

const BASE: &str = include_str!("base.js");
const LOCALE: &str = include_str!("locale.js");
const PRELUDE: &str = "prelude.js";

/// All of JavaScript but `performance`: nothing can time how long things take.
type Parts = (
    intrinsic::Date,
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Json,
    intrinsic::Proxy,
    intrinsic::MapSet,
    intrinsic::TypedArrays,
    intrinsic::Promise,
    intrinsic::WeakRef,
);

/// When a script has to be done.
#[derive(Debug, Default)]
struct Clock {
    ends: Cell<Option<Instant>>,
    was_late: Cell<bool>,
}

impl Clock {
    fn start(&self, limits: Limits) {
        self.was_late.set(false);
        self.ends.set(Instant::now().checked_add(limits.time));
    }

    fn is_over(&self) -> bool {
        let is_over = self.ends.get().is_some_and(|ends| Instant::now() >= ends);
        if is_over {
            self.was_late.set(true);
        }
        is_over
    }

    /// Does something that doesn't count.
    fn pause<T>(&self, wait: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let got = wait();
        let ends = self.ends.get();
        self.ends
            .set(ends.and_then(|ends| ends.checked_add(start.elapsed())));
        got
    }
}

/// How the thread talks to the one that runs scripts.
struct Line {
    orders: Receiver<Order>,
    messages: Sender<Message>,
    clock: Clock,
}

impl Line {
    /// Asks the host for something, and waits for the answer.
    fn ask(&self, name: String, args: Vec<Json>) -> Result<Json, String> {
        let gone = || "nobody is there to answer".to_owned();
        self.messages
            .send(Message::Call(name, args))
            .map_err(|_| gone())?;
        match self.clock.pause(|| self.orders.recv()) {
            Ok(Order::Answer(answer)) => answer,
            _ => Err(gone()),
        }
    }
}

/// Everything a script starts with.
struct Loaded {
    prepare: Persistent<Function<'static>>,
    tools: Persistent<Object<'static>>,
    has_locale: Cell<bool>,
    is_used: Cell<bool>,
    context: Context,
}

pub(crate) struct Engine<'a> {
    limits: Limits,
    prelude: &'a str,
    line: Rc<Line>,
    // Before the runtime, because it has to go first.
    loaded: Option<Loaded>,
    runtime: Runtime,
}

impl<'a> Engine<'a> {
    /// Runs scripts until nobody can send any more.
    pub fn work(
        limits: Limits,
        prelude: &'a str,
        orders: Receiver<Order>,
        messages: Sender<Message>,
    ) {
        let line = Rc::new(Line {
            orders,
            messages,
            clock: Clock::default(),
        });
        let mut engine = match Self::start(limits, prelude, Rc::clone(&line)) {
            Ok(engine) => engine,
            Err(error) => {
                drop(line.messages.send(Message::Ready(Err(error))));
                return;
            }
        };
        let mut is_wanted = line.messages.send(Message::Ready(Ok(()))).is_ok();
        while is_wanted && let Ok(order) = line.orders.recv() {
            if let Order::Run(job) = order {
                let ran = engine.run(&job);
                is_wanted = line.messages.send(Message::Done(Box::new(ran))).is_ok();
                engine.get_ready();
            }
        }
    }

    fn start(limits: Limits, prelude: &'a str, line: Rc<Line>) -> Result<Self, ScriptError> {
        let runtime = Runtime::new().map_err(ScriptError::engine)?;
        runtime.set_memory_limit(limits.memory);
        #[cfg(not(windows))]
        runtime.set_max_stack_size(STACK);
        let on_time = Rc::clone(&line);
        runtime.set_interrupt_handler(Some(Box::new(move || on_time.clock.is_over())));
        let mut engine = Self {
            limits,
            prelude,
            line,
            loaded: None,
            runtime,
        };
        engine.loaded = Some(engine.load()?);
        Ok(engine)
    }

    /// Makes what the next script starts with, while nobody is waiting.
    fn get_ready(&mut self) {
        if self.loaded.is_none() {
            self.runtime.run_gc();
            self.loaded = self.load().ok();
        }
    }

    fn load(&self) -> Result<Loaded, ScriptError> {
        self.line.clock.start(self.limits);
        let context = Context::custom::<Parts>(&self.runtime).map_err(ScriptError::engine)?;
        let (prepare, tools) = context.with(|ctx| {
            #[cfg(windows)]
            limit_calls(&ctx);
            fill(&ctx, self.prelude, &self.line)
                .map_err(|error| self.explain(&ctx, error, PRELUDE, Stage::Reading))
        })?;
        Ok(Loaded {
            prepare,
            tools,
            has_locale: Cell::new(false),
            is_used: Cell::new(false),
            context,
        })
    }

    fn run(&mut self, job: &Job) -> Ran {
        let old = self.loaded.take();
        let loaded = match old.filter(|loaded| !(job.fresh && loaded.is_used.get())) {
            Some(loaded) => loaded,
            None => match self.load() {
                Ok(loaded) => loaded,
                Err(error) => {
                    return Ran {
                        result: Err(error),
                        log: Vec::new(),
                        odd: None,
                        is_last: false,
                    };
                }
            },
        };
        loaded.is_used.set(true);
        self.line.clock.start(self.limits);
        let ran = loaded.context.with(|ctx| self.play(&ctx, &loaded, job));
        let is_spent = ran.result.as_ref().is_err_and(|error| {
            matches!(
                error.kind,
                ScriptErrorKind::Time | ScriptErrorKind::Memory | ScriptErrorKind::Engine
            )
        });
        if !is_spent && !job.fresh {
            self.loaded = Some(loaded);
        }
        ran
    }

    fn play(&self, ctx: &Ctx<'_>, loaded: &Loaded, job: &Job) -> Ran {
        let (mut stage, mut odd) = (Stage::Reading, None);
        let mut is_last = false;
        let result = evaluate(ctx, loaded, job, &mut stage, &mut odd, &mut is_last)
            .map_err(|error| self.explain(ctx, error, &job.file, stage))
            .and_then(|text| {
                let text = text.map(|text| serde_json::from_str(&text));
                text.transpose().map_err(|error| {
                    // It is JSON, so it goes too deep or has half a letter in it.
                    let why = format!("What it returns can't be taken over: {error}");
                    ScriptError::new(ScriptErrorKind::Threw, why)
                })
            });
        // Reading the lines runs a little JavaScript too.
        self.line.clock.start(self.limits);
        let log = lines(ctx, loaded).unwrap_or_else(|_| {
            ctx.catch();
            Vec::new()
        });
        Ran {
            result,
            log,
            odd,
            is_last,
        }
    }

    /// Puts what went wrong in words.
    fn explain(&self, ctx: &Ctx<'_>, error: Error, file: &str, stage: Stage) -> ScriptError {
        let caught = CaughtError::from_error(ctx, error);
        if self.line.clock.was_late.get() {
            return ScriptError::late(self.limits.time);
        }
        match caught {
            CaughtError::Exception(thrown) => {
                let name: Option<String> = thrown.get("name").ok();
                let name = name.filter(|name| !name.is_empty() && name != "Error");
                let message = thrown.message().unwrap_or_default();
                if message == "out of memory" {
                    return ScriptError::heavy(self.limits.memory);
                }
                let line = thrown.stack().and_then(|stack| line_in(&stack, file));
                let message = match (name, message.as_str()) {
                    (Some(name), "") => name,
                    (Some(name), message) => format!("{name}: {message}"),
                    (None, "") => "It stopped with an error that says nothing".to_owned(),
                    (None, message) => message.to_owned(),
                };
                let kind = match stage {
                    Stage::Reading => ScriptErrorKind::Syntax,
                    Stage::Running => ScriptErrorKind::Threw,
                };
                ScriptError::new(kind, message).on(line)
            }
            // There wasn't even room for the error.
            CaughtError::Value(value) if value.is_null() => ScriptError::heavy(self.limits.memory),
            CaughtError::Value(value) => {
                let what = read(ctx, value).map_or_else(
                    |_| "something".into(),
                    |json| {
                        json.as_str()
                            .map_or_else(|| json.to_string(), str::to_owned)
                    },
                );
                ScriptError::new(ScriptErrorKind::Threw, format!("It threw {what}"))
            }
            CaughtError::Error(Error::WouldBlock) => ScriptError::new(
                ScriptErrorKind::Threw,
                "It waits for a promise that is never kept",
            ),
            CaughtError::Error(error) => ScriptError::engine(error),
        }
    }
}

/// How far a script got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Reading,
    Running,
}

type Filled = (Persistent<Function<'static>>, Persistent<Object<'static>>);

/// Gives a new context what every script starts with.
fn fill<'js>(ctx: &Ctx<'js>, prelude: &str, line: &Rc<Line>) -> Result<Filled, Error> {
    let tools: Object<'js> = ctx.eval_with_options(BASE, named("base.js"))?;
    let line = Rc::clone(line);
    let ask = move |ctx: Ctx<'js>, name: String, args: Rest<Value<'js>>| {
        let args = args.0.into_iter().map(|arg| read(&ctx, arg));
        let args = args.collect::<Result<_, _>>()?;
        match line.ask(name, args) {
            Ok(answer) => ctx.json_parse(answer.to_string()),
            Err(message) => Err(Exception::throw_message(&ctx, &message)),
        }
    };
    let host = Function::new(ctx.clone(), ask)?;
    let prelude: Function<'js> = ctx.eval_with_options(prelude, named(PRELUDE))?;
    let prepare: Function<'js> = prelude.call((host,))?;
    Ok((Persistent::save(ctx, prepare), Persistent::save(ctx, tools)))
}

/// Runs a script, and gives what it returns as JSON.
fn evaluate(
    ctx: &Ctx<'_>,
    loaded: &Loaded,
    job: &Job,
    stage: &mut Stage,
    odd: &mut Option<String>,
    is_last: &mut bool,
) -> Result<Option<String>, Error> {
    if !loaded.has_locale.get()
        && ["toLocale", "Intl"]
            .iter()
            .any(|word| job.source.contains(word))
    {
        ctx.eval_with_options::<(), _>(LOCALE, named("locale.js"))?;
        loaded.has_locale.set(true);
    }
    let given = ctx.json_parse(job.given.to_string())?;
    let prepare = loaded.prepare.clone().restore(ctx)?;
    prepare.call::<_, ()>((given,))?;
    let compile = |source: &str| -> Result<Function<'_>, Error> {
        // On the first line, so that lines are counted from where they start.
        let source = format!("(async function () {{{source}\n}})");
        ctx.eval_with_options(source, named(&job.file))
    };
    let mut script = None;
    if job.shows_last {
        // Whether something is an expression is best left to who knows.
        script = last_returned(&job.source).into_iter().find_map(|source| {
            let made = compile(&source).ok();
            if made.is_none() {
                ctx.catch();
            }
            made
        });
    }
    let script = match script {
        Some(script) => script,
        None => compile(&job.source)?,
    };
    *stage = Stage::Running;
    let called = script.call::<_, MaybePromise<'_>>(());
    let result = called.and_then(|called| called.finish::<Value<'_>>());
    let globals = ctx.globals();
    *is_last = globals.contains_key(LAST)?;
    globals.remove(LAST)?;
    let result = result?;
    let text = ctx.json_stringify(result.clone())?;
    let text = text.map(|text| text.to_string()).transpose()?;
    if text.as_ref().is_some_and(|text| text.contains("null")) {
        let tools = loaded.tools.clone().restore(ctx)?;
        let found: String = tools.get::<_, Function<'_>>("oddNumber")?.call((result,))?;
        *odd = Some(found).filter(|found| !found.is_empty());
    }
    Ok(text)
}

/// Has calls stop at [`STACK`]. `rquickjs` takes more than 16 MB for no limit
/// at all, and then a script that calls itself for ever would end Zoba.
#[cfg(windows)]
fn limit_calls(ctx: &Ctx<'_>) {
    // SAFETY: the context is alive, and so is its runtime. Both are only used on
    // this thread, whose stack is larger than what is told here.
    unsafe {
        let runtime = qjs::JS_GetRuntime(ctx.as_raw().as_ptr());
        qjs::JS_SetMaxStackSize(runtime, STACK as _);
    }
}

/// How many places are tried as the start of the last statement.
const TRIES: usize = 3;

/// The global that is there once the last statement was reached. No script
/// calls anything of its own this.
const LAST: &str = "the last statement";

/// Where a statement may start.
struct Start {
    /// Right after the one before.
    at: usize,
    /// Its first word, past blanks and comments.
    word: Option<usize>,
}

/// What a statement declares, going by its first words. In brackets it would
/// be an expression, which declares nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Declares {
    Nothing,
    /// A function, which is there from the start of the script.
    Function,
    Class,
}

impl Start {
    fn declares(&self, source: &str) -> Declares {
        let words = self.word.map_or("", |word| &source[word..]);
        let after = |words: &str, word: &str| {
            let rest = words.strip_prefix(word)?;
            let is_whole =
                !rest.starts_with(|next: char| next.is_alphanumeric() || "_$".contains(next));
            is_whole.then(|| rest.trim_start().len())
        };
        let own = after(words, "async").map_or(words, |left| &words[words.len() - left..]);
        if after(own, "function").is_some() {
            Declares::Function
        } else if after(words, "class").is_some() {
            Declares::Class
        } else {
            Declares::Nothing
        }
    }

    /// Whether the first `}` that closes everything is its end.
    fn ends_at_brace(&self, source: &str) -> bool {
        let is_block = self
            .word
            .is_some_and(|word| source[word..].starts_with('{'));
        is_block || self.declares(source) != Declares::Nothing
    }
}

/// The places where statements may start, the first one first.
fn starts_of(source: &str) -> Vec<Start> {
    let start = |at: usize| Start { at, word: None };
    let mut starts = Vec::new();
    let mut own = start(0);
    let mut depth = 0_i32;
    let mut letters = source.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        let is_comment =
            letter == '/' && letters.peek().is_some_and(|(_, next)| "/*".contains(*next));
        if !is_comment && !letter.is_whitespace() {
            own.word.get_or_insert(at);
        }
        match letter {
            '"' | '\'' | '`' => {
                while let Some((_, inner)) = letters.next() {
                    if inner == '\\' {
                        letters.next();
                    } else if inner == letter {
                        break;
                    }
                }
            }
            '/' if letters.next_if(|(_, next)| *next == '/').is_some() => {
                while letters.next_if(|(_, next)| *next != '\n').is_some() {}
            }
            '/' if letters.next_if(|(_, next)| *next == '*').is_some() => {
                let mut last = ' ';
                for (_, inner) in letters.by_ref() {
                    if last == '*' && inner == '/' {
                        break;
                    }
                    last = inner;
                }
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' => depth -= 1,
            '}' => {
                depth -= 1;
                // It may go on, as in `{…}.name` or `() => {…}` in a list.
                let next = source[at + 1..].trim_start().chars().next();
                let goes_on = next.is_none_or(|next| "([`.,?:+-*/%<>=&|^)]}".contains(next));
                if depth == 0 && (!goes_on || own.ends_at_brace(source)) {
                    starts.push(std::mem::replace(&mut own, start(at + 1)));
                }
            }
            ';' if depth == 0 => starts.push(std::mem::replace(&mut own, start(at + 1))),
            _ => {}
        }
    }
    starts.push(own);
    starts
}

/// The source with its last statement returned, for each place where that may
/// start, the likeliest first. Those that make no sense don't compile: what is
/// added has to fit between statements, and not in a string or a comment.
fn last_returned(source: &str) -> Vec<String> {
    let mut starts = starts_of(source);
    let mut end = source.len();
    // Functions that are declared after everything else are there from the
    // start, so the last statement is the one before them.
    while let Some(last) = starts.pop_if(|own| {
        own.word.is_none_or(|word| source[word..].starts_with(';'))
            || own.declares(source) == Declares::Function
    }) {
        end = last.at;
    }
    let starts = starts.into_iter().rev().take(TRIES);
    starts
        .filter(|own| own.declares(source) == Declares::Nothing)
        .map(|own| {
            let (before, rest) = source.split_at(own.at);
            let (last, after) = rest.split_at(end - own.at);
            let last =
                last.trim_end_matches(|letter: char| letter == ';' || letter.is_whitespace());
            let gap = if own.at == 0 { "" } else { ";" };
            format!("{before}{gap}return (globalThis[{LAST:?}] = 1, ({last}\n));{after}")
        })
        .collect()
}

/// What was written to the console.
fn lines(ctx: &Ctx<'_>, loaded: &Loaded) -> Result<Vec<String>, Error> {
    let tools = loaded.tools.clone().restore(ctx)?;
    let lines: String = tools.get::<_, Function<'_>>("lines")?.call(())?;
    Ok(lines
        .split('\0')
        .filter(|_| !lines.is_empty())
        .map(str::to_owned)
        .collect())
}

/// A JavaScript value as JSON. What JSON has no word for is `null`.
fn read<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Result<Json, Error> {
    let Some(text) = ctx.json_stringify(value)? else {
        return Ok(Json::Null);
    };
    serde_json::from_str(&text.to_string()?)
        .map_err(|error| Exception::throw_message(ctx, &error.to_string()))
}

/// Runs code as a page would, under a name that errors can point to.
fn named(file: &str) -> EvalOptions {
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some(file.to_owned());
    options
}

/// The line of `file` that an error happened on, from the calls that led to
/// it.
fn line_in(stack: &str, file: &str) -> Option<usize> {
    let mut rest = stack;
    while let Some(at) = rest.find(file) {
        rest = &rest[at + file.len()..];
        let digits = rest.strip_prefix(':').map(|rest| {
            let end = rest.find(|letter: char| !letter.is_ascii_digit());
            &rest[..end.unwrap_or(rest.len())]
        });
        if let Some(line) = digits.and_then(|digits| digits.parse().ok()) {
            return Some(line);
        }
    }
    None
}
