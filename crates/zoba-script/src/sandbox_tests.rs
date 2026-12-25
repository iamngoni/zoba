//
//  Zoba
//  sandbox_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::time::Instant;

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::json;

use super::*;
use crate::ScriptErrorKind;

const PRELUDE: &str = "(host) => (given) => { globalThis.given = given; globalThis.ask = host; }";

fn sandbox() -> Sandbox {
    let limits = Limits {
        time: Duration::from_millis(300),
        memory: 32 << 20,
    };
    Sandbox::new(limits, PRELUDE).expect("a sandbox")
}

fn job(source: &str) -> Job {
    Job {
        file: "bars.js".to_owned(),
        source: source.to_owned(),
        given: Json::Null,
        fresh: true,
        shows_last: false,
    }
}

fn run(source: &str) -> Ran {
    sandbox().run(job(source), &mut ())
}

fn result(source: &str) -> Json {
    let ran = run(source);
    ran.result
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .unwrap_or(json!("nothing"))
}

fn error(source: &str) -> ScriptError {
    match run(source).result {
        Err(error) => error,
        Ok(result) => panic!("{source} gave {result:?}"),
    }
}

#[test]
fn gives_what_a_script_returns() {
    assert_eq!(result("return 1 + 1"), json!(2));
    assert_eq!(
        result("return [{type: 'rect', x: 1.5, dash: undefined, call() {}}]"),
        json!([{"type": "rect", "x": 1.5}])
    );
    assert_eq!(result("const a = 1;"), json!("nothing"));
    assert_eq!(result("return 'it’s ☂ 👋' // done"), json!("it’s ☂ 👋"));
    assert_eq!(result("x = 3; return x"), json!(3), "as loose as a page");
    assert_eq!(
        result("return await new Promise((done) => done(7))"),
        json!(7)
    );
    assert_eq!(
        result("return Promise.all([1, 2].map(async (n) => n * 2))"),
        json!([2, 4])
    );
}

#[test]
fn says_what_went_wrong_and_where() {
    let missing = error("const a = 1;\nconst b = a + nope;\nreturn b");
    assert_eq!(
        (missing.kind, missing.line),
        (ScriptErrorKind::Threw, Some(2))
    );
    assert_eq!(
        missing.to_string(),
        "ReferenceError: nope is not defined (line 2)"
    );
    let first = error("nope()");
    assert_eq!(first.line, Some(1));

    let inner = error(
        "function deep(n) {\n  if (n === 0) throw new Error('No room');\n  deep(n - 1);\n}\n\ndeep(3)",
    );
    assert_eq!(inner.to_string(), "No room (line 2)");

    let written = error("const a = 1;\n\nreturn a +;");
    assert_eq!(
        (written.kind, written.line),
        (ScriptErrorKind::Syntax, Some(3)),
        "{written}"
    );
    assert!(written.message.starts_with("SyntaxError: "), "{written}");

    let parsed = error("return JSON.parse('{')");
    assert_eq!(
        (parsed.kind, parsed.line),
        (ScriptErrorKind::Threw, Some(1)),
        "{parsed}"
    );
    assert_eq!(error("throw 'no'").to_string(), "It threw no");
    assert_eq!(error("throw {a: 1}").to_string(), "It threw {\"a\":1}");
    assert_eq!(
        error("throw new Error()").message,
        "It stopped with an error that says nothing"
    );
    assert_eq!(
        error("const a = {}; a.a = a; return a").kind,
        ScriptErrorKind::Threw
    );
    assert_eq!(
        error("await new Promise(() => {})").message,
        "It waits for a promise that is never kept"
    );
    assert_eq!(
        error("await null;\nawait Promise.reject(new TypeError('late'))").to_string(),
        "TypeError: late (line 2)"
    );
}

#[test]
fn stops_what_would_never_end() {
    for source in [
        "while (true) {}",
        "for (;;) { try { while (true) {} } catch {} finally {} }",
        "const again = () => Promise.resolve().then(again); return again()",
        "return {toJSON() { while (true) {} }}",
        "return /^(a+)+$/.test('a'.repeat(40) + 'b')",
        "return Array.from({length: 1e9}, (_, n) => n % 2).length",
    ] {
        let start = Instant::now();
        let error = error(source);
        assert!(
            matches!(error.kind, ScriptErrorKind::Time | ScriptErrorKind::Memory),
            "{source}: {error}"
        );
        assert!(start.elapsed() < Duration::from_secs(4), "{source}");
    }
    assert_eq!(
        error("while (true) {}").to_string(),
        "It was stopped because it ran for more than 0.3 seconds"
    );
}

#[test]
fn stops_what_takes_too_much_room() {
    for source in [
        "const all = []; for (;;) all.push(new Array(1000).fill(1))",
        "let a = 'x'; for (;;) a += a + 'y'",
        "return new Array(1e8).fill(0)",
        "return new Uint8Array(1e9).length",
        "const all = []; for (;;) { try { for (;;) all.push('x'.repeat(5000) + all.length) } catch {} }",
    ] {
        let error = error(source);
        assert!(
            matches!(
                error.kind,
                ScriptErrorKind::Memory | ScriptErrorKind::Time | ScriptErrorKind::Threw
            ),
            "{source}: {error}"
        );
    }
    assert_eq!(
        error("const all = []; for (;;) all.push(new Array(1000).fill(1))").to_string(),
        "It was stopped because it used more than 32 MB of memory"
    );
}

#[test]
fn lets_calls_go_deep() {
    assert_eq!(
        result("const sum = (n) => n === 0 ? 0 : n + sum(n - 1); return sum(9000)"),
        json!(40_504_500)
    );
}

#[test]
fn calls_do_not_go_on_for_ever() {
    let deep = error("const down = (n) => down(n + 1) + 1;\nreturn down(0)");
    assert_eq!(deep.kind, ScriptErrorKind::Threw, "{deep}");
    assert_eq!(deep.line, Some(1));
}

#[test]
fn what_is_returned_can_be_too_deep() {
    for deep in ["200", "1e5"] {
        let source = format!("let a = []; for (let n = 0; n < {deep}; n++) a = [a]; return a");
        let error = error(&source);
        assert_eq!(error.kind, ScriptErrorKind::Threw, "{deep}: {error}");
    }
}

#[test]
fn half_a_letter_cannot_be_returned() {
    let half = error("return '😀'.slice(0, 1)");
    assert_eq!(half.kind, ScriptErrorKind::Threw);
    assert!(half.message.contains("can't be taken over"), "{half}");
}

#[test]
fn works_again_after_a_script_was_stopped() {
    let mut sandbox = sandbox();
    for source in [
        "while (true) {}",
        "const all = []; for (;;) all.push(new Array(1000).fill(1))",
        "return a +",
        "const down = () => down(); down()",
    ] {
        for fresh in [true, false] {
            let ran = sandbox.run(
                Job {
                    fresh,
                    ..job(source)
                },
                &mut (),
            );
            assert!(ran.result.is_err());
            let next = sandbox.run(job("return 1"), &mut ());
            assert_eq!(next.result, Ok(Some(json!(1))), "after {source}");
        }
    }
}

#[test]
fn has_nothing_that_reaches_outside() {
    for name in [
        "require",
        "process",
        "fetch",
        "XMLHttpRequest",
        "WebSocket",
        "Deno",
        "std",
        "os",
        "bjson",
        "scriptArgs",
        "performance",
        "setTimeout",
        "navigator",
        "import.meta",
    ] {
        let script = format!("return typeof {name}");
        let found = run(&script).result;
        assert!(
            found.is_err() || found == Ok(Some(json!("undefined"))),
            "{name} is there: {found:?}"
        );
    }
    let import = error("await import('fs')");
    assert_eq!(import.kind, ScriptErrorKind::Threw, "{import}");
}

/// Writes down what it is asked, and answers with how many there were.
#[derive(Default)]
struct Counting(Vec<String>);

impl Host for Counting {
    fn call(&mut self, name: &str, args: Vec<Json>) -> Result<Json, String> {
        self.0.push(format!("{name} {}", Json::Array(args)));
        match name {
            "fail" => Err("there is no such layer".to_owned()),
            "slow" => {
                thread::sleep(Duration::from_millis(500));
                Ok(json!("slept"))
            }
            _ => Ok(json!({"count": self.0.len()})),
        }
    }
}

#[test]
fn asks_its_host() {
    let mut host = Counting::default();
    let source =
        "const first = ask('find', 'Bills', {deep: true}, undefined);\nreturn [first, ask('get')]";
    let ran = sandbox().run(job(source), &mut host);
    assert_eq!(
        ran.result,
        Ok(Some(json!([{"count": 1}, {"count": 2}]))),
        "{:?}",
        host.0
    );
    assert_eq!(host.0, ["find [\"Bills\",{\"deep\":true},null]", "get []"]);

    let ran = sandbox().run(job("const a = 1;\nask('fail');"), &mut host);
    assert_eq!(
        ran.result.expect_err("an error").to_string(),
        "there is no such layer (line 2)"
    );
    let ran = sandbox().run(
        job("try { ask('fail') } catch (error) { return error.message }"),
        &mut host,
    );
    assert_eq!(ran.result, Ok(Some(json!("there is no such layer"))));
    assert_eq!(
        run("ask('find')").result.expect_err("nobody").message,
        "`find` can't be used here"
    );
}

#[test]
fn waiting_for_an_answer_takes_no_time() {
    let ran = sandbox().run(
        job("const got = ask('slow'); for (let n = 0; n < 1e5; n++); return got"),
        &mut Counting::default(),
    );
    assert_eq!(ran.result, Ok(Some(json!("slept"))));
}

/// What the last statement of a script comes to, when it shows that.
fn last(source: &str) -> Option<Json> {
    let mut sandbox = sandbox();
    let job = Job {
        shows_last: true,
        fresh: false,
        ..job(source)
    };
    let ran = sandbox.run(job, &mut ());
    let result = ran
        .result
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert!(ran.is_last || result.is_none(), "{source}");
    // Nothing is left of how it is done.
    let left = sandbox.run(job_that_lists_globals(), &mut ());
    assert_eq!(left.result, Ok(Some(json!([]))), "{source}");
    result
}

fn job_that_lists_globals() -> Job {
    Job {
        fresh: false,
        ..job("return Object.getOwnPropertyNames(globalThis).filter((name) => name.includes(' '))")
    }
}

#[test]
fn the_last_statement_can_be_the_result() {
    for (source, value) in [
        ("1 + 1", json!(2)),
        ("1 + 1;\n\n", json!(2)),
        ("// a sum\n1 + 1 // two", json!(2)),
        ("const a = 2; a * 3", json!(6)),
        ("const a = 2;\na * 3;", json!(6)),
        (
            "let a = 0;\nfor (const n of [1, 2]) { a += n; }\na",
            json!(3),
        ),
        (
            "const f = (n) => { const m = n; return m * 2; };\nf(4)",
            json!(8),
        ),
        (
            "[1, 2].map((n) => {\n  const m = n;\n  return m + 1;\n})",
            json!([2, 3]),
        ),
        ("({a: 1})", json!({"a": 1})),
        (
            "const a = 1;\n({\n  a,\n  b: 'x; y',\n})",
            json!({"a": 1, "b": "x; y"}),
        ),
        ("'it\\'s; fine'", json!("it's; fine")),
        ("/* one; two */ `a;b`", json!("a;b")),
        ("await Promise.resolve(7)", json!(7)),
        ("a = 5", json!(5)),
        ("if (false) return 1; 'late'", json!("late")),
    ] {
        assert_eq!(last(source), Some(value), "{source}");
    }
    for source in [
        "",
        "  // nothing",
        "const a = 1",
        "for (const n of [1, 2]) n",
        "for (let n = 0; n < 2; n++) n;",
        "if (true) { 1 } else { 2 }",
        "try { 1; } catch (e) { 2; }",
        "while (false) 1",
        "undefined",
        "() => 1",
        "function a() { return 1; }",
    ] {
        assert_eq!(last(source), None, "{source}");
    }
}

#[test]
fn functions_at_the_end_are_there_from_the_start() {
    let helpers =
        "\n\n// Helpers\nfunction twice(n) { return n * by; }\nasync function other() {}\n";
    let main = "const by = 2; twice(4);";
    assert_eq!(last(&format!("{main}{helpers}")), Some(json!(8)));
    assert_eq!(
        last(&format!("{main} twice(5);;{helpers};\n;")),
        Some(json!(10))
    );
    assert_eq!(last(&format!("const by = 2;{helpers}")), None);
    assert_eq!(last("function one() { return 1; }"), None);
    assert_eq!(last("class A {}"), None);
    assert_eq!(last("function one() { return 1; } one()"), Some(json!(1)));
    // After a function there is always another statement.
    assert_eq!(
        last("let n = 0; function f() {}[1, 2].map((v) => v + 1)"),
        Some(json!([2, 3]))
    );
    assert_eq!(last("let n = 1; { n = 2; } [n]"), Some(json!([2])));
    // Words that only start like it are something else.
    assert_eq!(last("const functions = 3; functions"), Some(json!(3)));
    assert_eq!(last("const classes = 4; classes"), Some(json!(4)));
}

#[test]
fn what_is_returned_on_purpose_is_told_apart() {
    let mut sandbox = sandbox();
    let mut ran = |source: &str, shows_last: bool| {
        let job = Job {
            shows_last,
            ..job(source)
        };
        let ran = sandbox.run(job, &mut ());
        (ran.result.unwrap(), ran.is_last)
    };
    assert_eq!(ran("return 1", true), (Some(json!(1)), false));
    assert_eq!(ran("if (true) return 1; 2", true), (Some(json!(1)), false));
    assert_eq!(ran("if (false) return 1; 2", true), (Some(json!(2)), true));
    assert_eq!(ran("1; 2", false), (None, false));
}

#[test]
fn mistakes_are_told_the_same_way_with_the_last_statement_shown() {
    for source in [
        "const a = 1;\na.b.c",
        "const a = 1;\n\nb",
        "let a = ;\n1",
        "1;\n2 +",
        "(1;\n2)",
        "f(1; 2)",
        // This calls the function, however much it looks like two lines.
        "const f = function () { return 1; }\n[f()].length",
    ] {
        let run = |shows_last: bool| {
            let job = Job {
                shows_last,
                ..job(source)
            };
            sandbox().run(job, &mut ()).result
        };
        assert!(run(true).is_err(), "{source}");
        assert_eq!(run(true), run(false), "{source}");
    }
}

#[test]
fn keeps_what_is_left_behind_only_when_asked() {
    let mut sandbox = sandbox();
    let mut keep = |source: &str, fresh: bool| {
        let given = json!({"n": 1});
        let job = Job {
            given,
            fresh,
            ..job(source)
        };
        sandbox.run(job, &mut ()).result.expect("no mistakes")
    };
    keep(
        "list = 'Bills'; const own = 1; Array.prototype.odd = 1",
        false,
    );
    assert_eq!(
        keep("return [list, typeof own, [].odd, given.n]", false),
        Some(json!(["Bills", "undefined", 1, 1]))
    );
    assert_eq!(
        keep("return [typeof list, [].odd]", true),
        Some(json!(["undefined", null]))
    );
    keep("list = 'Rent'", true);
    assert_eq!(
        keep("return typeof list", false),
        Some(json!("undefined")),
        "a fresh run leaves nothing either"
    );
}

#[test]
fn keeps_the_lines_of_the_console() {
    let ran = run(
        "console.log('a', 1, {b: [2]}, null, undefined); print(new TypeError('odd')); console.error(() => 1); nope",
    );
    assert_eq!(
        ran.log,
        [
            "a 1 {\"b\":[2]} null undefined",
            "TypeError: odd",
            "[function ]"
        ]
    );
    assert!(ran.result.is_err(), "lines are kept when it fails");
    assert_eq!(run("return 1").log, [""; 0]);
    assert_eq!(run("console.log('')").log, [""; 0], "nothing worth showing");

    let many =
        run("for (let n = 0; n < 1000; n++) console.log(n); console.log('x'.repeat(1e6))").log;
    assert_eq!((many.len(), many[200].as_str()), (201, "… and more"));
    let long = run("console.log('x'.repeat(1e6))").log;
    assert_eq!(long[0].chars().count(), 2001);
    let cyclic = run("const a = {}; a.a = a; console.log(a, 10n)").log;
    assert_eq!(cyclic, ["[object Object] 10"]);
}

#[test]
fn points_at_numbers_that_are_not() {
    let odd = |source: &str| run(source).odd;
    assert_eq!(
        odd("return [{x: 1}, {x: 2, dash: [1, 0 / 0]}]").as_deref(),
        Some("[1].dash[1] is NaN")
    );
    assert_eq!(odd("return {w: 1 / 0}").as_deref(), Some("w is Infinity"));
    assert_eq!(odd("return NaN").as_deref(), Some("it is NaN"));
    assert_eq!(odd("return [null, {a: null}]"), None);
    assert_eq!(odd("return [{x: 1}]"), None);
}

#[test]
fn writes_numbers_and_dates_for_people() {
    let written = result(
        "const day = new Date(Date.UTC(2026, 11, 23, 15, 4));
        return [
          (1234567.891).toLocaleString(),
          (1234.5).toLocaleString('en-US', {style: 'currency', currency: 'USD'}),
          (0.256).toLocaleString(undefined, {style: 'percent'}),
          new Intl.NumberFormat('en', {notation: 'compact'}).format(12345),
          (1234.5).toLocaleString('de-DE'),
          (1.005).toLocaleString('en', {maximumFractionDigits: 2}),
          (-3).toLocaleString('en', {signDisplay: 'always'}),
          day.toLocaleDateString('en-US', {month: 'short', day: 'numeric', timeZone: 'UTC'}),
          day.toLocaleTimeString('en-US', {hour: 'numeric', minute: '2-digit', timeZone: 'UTC'}),
          new Intl.DateTimeFormat('en-GB', {timeZone: 'UTC'}).format(day),
        ]",
    );
    assert_eq!(
        written,
        json!([
            "1,234,567.891",
            "$1,234.50",
            "26%",
            "12K",
            "1.234,5",
            "1.01",
            "-3",
            "Dec 23",
            "3:04 PM",
            "23/12/2026"
        ])
    );
}

#[test]
fn refuses_a_prelude_with_a_mistake() {
    let start = |prelude: &str| Sandbox::new(Limits::default(), prelude).map(drop);
    assert_eq!(
        start("(host) =>").expect_err("a mistake").kind,
        ScriptErrorKind::Syntax
    );
    assert!(start("(host) => nope").is_err());
    assert!(start("1").is_err());
    assert_eq!(start(PRELUDE), Ok(()));
    assert_eq!(format!("{:?}", sandbox()), "Sandbox { .. }");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: RngSeed::Fixed(24), ..ProptestConfig::default() })]

    /// Whatever is run, the next script isn't bothered by it.
    #[test]
    fn nothing_breaks_it(source in ".{0,60}", tail in "[(){}\\[\\];,'\"`/*.=<>!&|a-z0-9 \n]{0,40}") {
        let mut sandbox = sandbox();
        let ran = sandbox.run(job(&format!("{source}{tail}")), &mut ());
        if let Err(error) = &ran.result {
            prop_assert!(!error.message.is_empty());
        }
        let next = sandbox.run(job("return typeof given"), &mut ());
        prop_assert_eq!(next.result, Ok(Some(json!("object"))));
    }

    /// Showing the last statement changes nothing about what a script does,
    /// however its statements are written after each other.
    #[test]
    fn the_last_statement_changes_nothing_else(
        parts in prop::collection::vec(prop::sample::select(&[
            "n += 1;", "n *= 2\n", "if (n > 2) { n -= 1; }", "for (let i = 0; i < 2; i++) n += i;",
            "print('a; b', n);", "print(`${n}; }`)\n", "// c; d {\n", "/* e; ( */", "{ const n2 = n; n = n2 + 3; }",
            "[1, 2].forEach((v) => { n += v; });", "function f() { return n; }", "n = f2(n);", "n\n", "({n});",
            "try { n.a.b; } catch (error) { n = 1; }", "if (n > 40) return n;", "'x\\'; y';",
            "print(f());", "async function g() { return `}`; }", "class A { b() { return n; } }", "print(typeof g);",
            "function* h(a = {}) { yield n; }", "functions = 3;", "do n += 1; while (n < 3)\n", "/* helpers */",
        ][..]), 0..9),
        gap in prop::sample::select(&["", " ", "\n"][..]),
    ) {
        let start = "n = 1; const f2 = (v) => { const w = v + 1; return w; };";
        let source = format!("{start}{}", parts.join(gap));
        let ran = |shows_last: bool| {
            let mut sandbox = sandbox();
            let first = Job { fresh: false, shows_last, ..job(&source) };
            let ran = sandbox.run(first, &mut ());
            let after = sandbox.run(Job { fresh: false, ..job("return n") }, &mut ());
            (ran, after.result)
        };
        let ((plain, n), (shown, n2)) = (ran(false), ran(true));
        prop_assert_eq!(&plain.log, &shown.log, "{}", source);
        prop_assert_eq!(n, n2, "{}", source);
        prop_assert_eq!(plain.result.is_ok(), shown.result.is_ok(), "{}", source);
        if !shown.is_last {
            prop_assert_eq!(plain.result, shown.result, "{}", source);
        }
    }

    /// Any data comes back as it went in.
    #[test]
    fn data_goes_through_unchanged(numbers in prop::collection::vec(-1e9..1e9_f64, 0..8), whole in any::<i32>(), words in "\\PC{0,30}") {
        let numbers: Vec<_> = numbers.into_iter().map(|number| number.trunc() + 0.5).collect();
        let given = json!({"numbers": numbers, "whole": whole, "words": words, "deep": {"on": true, "none": null}});
        let mut sandbox = sandbox();
        let ran = sandbox.run(Job { given: given.clone(), ..job("return given") }, &mut ());
        prop_assert_eq!(ran.result, Ok(Some(given)));
        prop_assert_eq!(ran.odd, None);
    }
}
