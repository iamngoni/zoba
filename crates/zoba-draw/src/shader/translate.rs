//
//  Zoba
//  translate.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns GLSL into SkSL, the language Skia runs.
//!
//! The two are close relatives, and this works around where they differ:
//!
//! - Skia has no variables outside functions. A shader's own become parts of
//!   one value, `zg`, which every function that needs it is given.
//! - A picture can't be given to a function. A function that takes one is
//!   written out once for each picture it is used with.
//! - `discard` and `fwidth` don't exist. The first becomes a mark in `zg`. For
//!   the second the shader runs three times, for a pixel and two beside it.
//! - Pictures start at the bottom in GLSL and at the top in Skia.
//!
//! Every word stays on the line it was on, so what Skia says about a mistake
//! points at the right one.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt::Write as _,
    ops::Range,
    sync::Arc,
};

use super::{
    ShaderError,
    glsl::{Kind, Token, arguments},
};

/// A value a shader takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Uniform {
    /// What the shader calls it.
    pub name: Arc<str>,
    /// What it is called in the translation.
    pub code: Arc<str>,
    pub ty: Arc<str>,
    /// How many there are, for a list.
    pub count: usize,
}

#[derive(Debug)]
pub(super) struct Translated {
    pub code: String,
    pub uniforms: Vec<Uniform>,
}

const TYPES: [&str; 17] = [
    "void",
    "bool",
    "int",
    "float",
    "vec2",
    "vec3",
    "vec4",
    "bvec2",
    "bvec3",
    "bvec4",
    "ivec2",
    "ivec3",
    "ivec4",
    "mat2",
    "mat3",
    "mat4",
    "sampler2D",
];

const PRECISION: [&str; 3] = ["highp", "mediump", "lowp"];

/// Words that mean something to Skia and nothing to GLSL, so people use them
/// as names.
const TAKEN: [&str; 47] = [
    "half",
    "half2",
    "half3",
    "half4",
    "float2",
    "float3",
    "float4",
    "int2",
    "int3",
    "int4",
    "bool2",
    "bool3",
    "bool4",
    "uint",
    "uint2",
    "uint3",
    "uint4",
    "short",
    "short2",
    "short3",
    "short4",
    "ushort",
    "ushort2",
    "ushort3",
    "ushort4",
    "shader",
    "colorFilter",
    "blender",
    "sample",
    "sampler",
    "texture",
    "inline",
    "noinline",
    "pure",
    "buffer",
    "readonly",
    "writeonly",
    "workgroup",
    "layout",
    "flat",
    "noperspective",
    "in",
    "out",
    "main",
    "zg",
    "half2x2",
    "half3x3",
];

/// Functions Skia brings that GLSL doesn't have, so shaders bring their own.
const BROUGHT: [&str; 11] = [
    "saturate",
    "unpremul",
    "fma",
    "toLinearSrgb",
    "fromLinearSrgb",
    "mulsign",
    "isnan",
    "isinf",
    "inverse",
    "eval",
    "blend",
];

/// Functions both have. GLSL lets a value take the name of one, Skia doesn't.
const SHARED: [&str; 49] = [
    "radians",
    "degrees",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "pow",
    "exp",
    "log",
    "exp2",
    "log2",
    "sqrt",
    "inversesqrt",
    "abs",
    "sign",
    "floor",
    "ceil",
    "fract",
    "mod",
    "min",
    "max",
    "clamp",
    "mix",
    "step",
    "smoothstep",
    "length",
    "distance",
    "dot",
    "cross",
    "normalize",
    "faceforward",
    "reflect",
    "refract",
    "matrixCompMult",
    "lessThan",
    "lessThanEqual",
    "greaterThan",
    "greaterThanEqual",
    "equal",
    "notEqual",
    "any",
    "all",
    "not",
    "determinant",
    "transpose",
    "outerProduct",
    "asinh",
];

/// Newer functions Skia keeps from shaders like these, and what they work out
/// to for a value `x`.
const LATER: [(&str, &str); 6] = [
    ("tanh", "1.0-2.0/(exp(2.0*clamp(x,-20.0,20.0))+1.0)"),
    ("sinh", "0.5*(exp(x)-exp(-x))"),
    ("cosh", "0.5*(exp(x)+exp(-x))"),
    ("round", "floor(x+0.5)"),
    ("roundEven", "floor(x+0.5)"),
    ("trunc", "sign(x)*floor(abs(x))"),
];

/// Values Shadertoy hands every shader without being asked.
const TOY: [(&str, &str); 9] = [
    ("iResolution", "vec3"),
    ("iTime", "float"),
    ("iTimeDelta", "float"),
    ("iFrame", "int"),
    ("iMouse", "vec4"),
    ("iChannel0", "sampler2D"),
    ("iChannel1", "sampler2D"),
    ("iChannel2", "sampler2D"),
    ("iChannel3", "sampler2D"),
];

struct Param {
    ty: Arc<str>,
    name: Option<Arc<str>>,
    /// Its words, with the comma left out.
    words: Range<usize>,
}

struct Function {
    name: Arc<str>,
    result: Arc<str>,
    line: u32,
    params: Vec<Param>,
    /// With its brackets. `None` when it is only announced.
    body: Option<Range<usize>>,
}

/// A variable outside functions that can change.
struct Global {
    name: Arc<str>,
    ty: Arc<str>,
    /// The words after its name that say how many there are.
    size: Range<usize>,
    start: Start,
}

/// What a variable is before the shader runs.
enum Start {
    Nothing,
    Words(Range<usize>),
    /// Where the pixel is, from 0 to 1.
    Place,
}

/// What stands outside functions, in order.
enum Item {
    /// Constants and structs, which stay as they are.
    Keep(Range<usize>),
    Function(usize),
}

#[derive(Default)]
struct Shader {
    tokens: Vec<Token>,
    items: Vec<Item>,
    functions: Vec<Function>,
    globals: Vec<Global>,
    uniforms: Vec<Uniform>,
    structs: HashSet<Arc<str>>,
    constants: HashSet<Arc<str>>,
    /// Other names for the colour that comes out.
    outputs: HashSet<Arc<str>>,
}

pub(super) fn translate(tokens: Vec<Token>) -> Result<Translated, ShaderError> {
    let mut shader = Shader {
        tokens,
        ..Shader::default()
    };
    shader.read()?;
    let is_toy = !shader.functions.iter().any(|own| &*own.name == "main")
        && shader.functions.iter().any(|own| &*own.name == "mainImage");
    if is_toy {
        shader.bring_toys();
    } else if !shader.functions.iter().any(|own| &*own.name == "main") {
        return Err(ShaderError {
            line: None,
            message: "there is no `void main()`, which is where a shader starts".into(),
        });
    }
    Writer::new(&shader, is_toy).write()
}

impl Shader {
    fn text(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |token| &*token.text)
    }

    fn error(&self, at: usize, message: &str) -> ShaderError {
        let last = self.tokens.last().map_or(1, |token| token.line);
        ShaderError::at(
            self.tokens.get(at).map_or(last, |token| token.line),
            message,
        )
    }

    fn is_type(&self, at: usize) -> bool {
        let text = self.text(at);
        TYPES.contains(&text) || self.structs.contains(text)
    }

    /// The place after the next `;` that isn't inside brackets.
    fn after(&self, at: usize) -> Result<usize, ShaderError> {
        let mut depth = 0;
        for place in at..self.tokens.len() {
            match self.text(place) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                ";" if depth == 0 => return Ok(place + 1),
                _ => {}
            }
        }
        Err(self.error(at, "a `;` is missing after this"))
    }

    /// The place after the bracket that closes the one at `at`.
    fn closed(&self, at: usize) -> Result<usize, ShaderError> {
        arguments(&self.tokens, at)
            .map(|(_, end)| end)
            .ok_or_else(|| self.error(at, "this bracket is never closed"))
    }

    fn read(&mut self) -> Result<(), ShaderError> {
        let mut at = 0;
        while at < self.tokens.len() {
            at = match self.text(at) {
                ";" | "smooth" | "flat" | "highp" | "mediump" | "lowp" => at + 1,
                "precision" | "invariant" => self.after(at)?,
                "layout" => self.closed(at + 1)?,
                "uniform" => self.uniform(at + 1)?,
                "varying" | "attribute" | "in" => self.passed(at + 1)?,
                "out" => self.output(at + 1)?,
                "const" => {
                    let end = self.after(at)?;
                    self.constant(at..end);
                    end
                }
                "struct" => {
                    self.structs.insert(self.text(at + 1).into());
                    let end = self.after(at)?;
                    self.items.push(Item::Keep(at..end));
                    end
                }
                _ if self.is_type(at) && self.text(at + 2) == "(" => self.function(at)?,
                _ if self.is_type(at) => self.global(at)?,
                other => {
                    let message = format!("`{other}` can't be here, outside a function");
                    return Err(self.error(at, &message));
                }
            };
        }
        Ok(())
    }

    /// The names a statement declares: each with what comes after it, up to
    /// the next comma.
    fn names(&self, at: usize, end: usize) -> Vec<(Arc<str>, Range<usize>)> {
        let mut names = Vec::new();
        let mut start = at;
        let mut depth = 0;
        for place in at..end {
            match self.text(place) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                "," | ";" if depth == 0 => {
                    if start < place {
                        names.push((self.text(start).into(), start + 1..place));
                    }
                    start = place + 1;
                }
                _ => {}
            }
        }
        names
    }

    /// Where the type of a declaration is.
    fn type_at(&self, mut at: usize) -> usize {
        while PRECISION.contains(&self.text(at)) || self.text(at) == "const" {
            at += 1;
        }
        at
    }

    fn uniform(&mut self, at: usize) -> Result<usize, ShaderError> {
        let end = self.after(at)?;
        let at = self.type_at(at);
        let ty: Arc<str> = self.text(at).into();
        if !TYPES.contains(&&*ty) || &*ty == "void" {
            let message = format!("a uniform can't be a `{ty}`");
            return Err(self.error(at, &message));
        }
        for (name, size) in self.names(at + 1, end) {
            let count = match self.text(size.start) {
                "[" => self.count(size.start + 1)?,
                _ => 1,
            };
            self.uniforms.push(Uniform {
                code: safe(&name).into(),
                name,
                ty: ty.clone(),
                count,
            });
        }
        Ok(end)
    }

    /// How many a list has: a number, or a constant that is one.
    fn count(&self, at: usize) -> Result<usize, ShaderError> {
        let wrong = || self.error(at, "the length of a list has to be a whole number");
        let text = self.text(at);
        if let Ok(count) = text.parse() {
            return Ok(count);
        }
        let place = self
            .tokens
            .iter()
            .position(|token| token.is(text))
            .filter(|_| self.constants.contains(text))
            .ok_or_else(wrong)?;
        self.text(place + 2).parse().map_err(|_| wrong())
    }

    /// Something a page would hand over from its corners. There is only one
    /// that makes sense here: where the pixel is.
    fn passed(&mut self, at: usize) -> Result<usize, ShaderError> {
        let end = self.after(at)?;
        let at = self.type_at(at);
        let ty: Arc<str> = self.text(at).into();
        for (name, size) in self.names(at + 1, end) {
            let start = if &*ty == "vec2" {
                Start::Place
            } else {
                Start::Nothing
            };
            self.globals.push(Global {
                name,
                ty: ty.clone(),
                size,
                start,
            });
        }
        Ok(end)
    }

    fn output(&mut self, at: usize) -> Result<usize, ShaderError> {
        let end = self.after(at)?;
        let at = self.type_at(at);
        for (name, _) in self.names(at + 1, end) {
            self.outputs.insert(name);
        }
        Ok(end)
    }

    fn constant(&mut self, words: Range<usize>) {
        let at = self.type_at(words.start);
        let names = self.names(at + 1, words.end);
        self.constants
            .extend(names.into_iter().map(|(name, _)| name));
        self.items.push(Item::Keep(words));
    }

    fn global(&mut self, at: usize) -> Result<usize, ShaderError> {
        let end = self.after(at)?;
        let ty: Arc<str> = self.text(at).into();
        for (name, rest) in self.names(at + 1, end) {
            let equals = rest.clone().find(|place| self.text(*place) == "=");
            self.globals.push(Global {
                name,
                ty: ty.clone(),
                size: rest.start..equals.unwrap_or(rest.end),
                start: equals.map_or(Start::Nothing, |equals| Start::Words(equals + 1..rest.end)),
            });
        }
        Ok(end)
    }

    fn function(&mut self, at: usize) -> Result<usize, ShaderError> {
        let open = at + 2;
        let (params, end) = arguments(&self.tokens, open)
            .ok_or_else(|| self.error(open, "this bracket is never closed"))?;
        let params = params
            .into_iter()
            .filter(|words| !words.is_empty() && self.text(words.start) != "void")
            .map(|words| {
                let is_plain = |place: &usize| {
                    !PRECISION.contains(&self.text(*place))
                        && !matches!(self.text(*place), "const" | "in" | "out" | "inout")
                };
                let ty = words.clone().find(is_plain).unwrap_or(words.start);
                Param {
                    ty: self.text(ty).into(),
                    name: (ty + 1 < words.end).then(|| self.text(ty + 1).into()),
                    words,
                }
            })
            .collect();
        let (body, end) = match self.text(end) {
            ";" => (None, end + 1),
            "{" => {
                let close = self.closed(end)?;
                (Some(end..close), close)
            }
            _ => return Err(self.error(end, "a function's `{` is missing here")),
        };
        let own = Function {
            name: self.text(at + 1).into(),
            result: self.text(at).into(),
            line: self.tokens[at].line,
            params,
            body,
        };
        // Everything is announced at the start, so what only announces goes.
        if own.body.is_some() {
            self.items.push(Item::Function(self.functions.len()));
            self.functions.push(own);
        }
        Ok(end)
    }

    fn bring_toys(&mut self) {
        for (name, ty) in TOY {
            let is_used = self.tokens.iter().any(|token| token.is(name));
            let is_known = self.uniforms.iter().any(|own| &*own.name == name);
            if is_used && !is_known {
                self.uniforms.push(Uniform {
                    name: name.into(),
                    code: name.into(),
                    ty: ty.into(),
                    count: 1,
                });
            }
        }
    }
}

/// What a value is called, so that it means nothing else to Skia.
fn safe(name: &str) -> String {
    if means_something(name) || SHARED.contains(&name) {
        format!("{name}_z")
    } else {
        name.to_owned()
    }
}

/// Whether Skia knows the name and GLSL doesn't.
fn means_something(name: &str) -> bool {
    TAKEN.contains(&name)
        || BROUGHT.contains(&name)
        || LATER.iter().any(|(later, _)| *later == name)
}

/// The translation as it is written. Lines never go back.
struct Page {
    text: String,
    line: u32,
}

impl Page {
    fn put(&mut self, text: &str, line: u32) {
        while self.line < line {
            self.text.push('\n');
            self.line += 1;
        }
        if !self.text.ends_with(['\n', '(', ' ', '.', '!']) && !text.starts_with([',', ';', '.']) {
            self.text.push(' ');
        }
        self.text.push_str(text);
    }
}

/// Which picture each parameter of a function stands for.
type Pictures = HashMap<Arc<str>, Arc<str>>;

struct Writer<'a> {
    shader: &'a Shader,
    is_toy: bool,
    /// Functions that need the shader's own variables.
    needy: HashSet<Arc<str>>,
    /// The pictures each function that takes some is used with.
    uses: HashMap<Arc<str>, BTreeSet<Vec<Arc<str>>>>,
    /// Where each derivative is worked out.
    slopes: Vec<usize>,
    later: BTreeSet<&'static str>,
}

/// Where in a function the writer is.
struct Spot<'a> {
    pictures: &'a Pictures,
    result: &'a str,
    /// The names declared in each block around it.
    scopes: Vec<HashSet<Arc<str>>>,
    depth: i32,
    declares: Option<Declares>,
}

/// A statement that declares variables.
struct Declares {
    depth: i32,
    /// The one being declared. It counts once its value is done, so
    /// `vec2 uv = uv * 2.0;` still means the one outside.
    name: Option<Arc<str>>,
    /// Whether the next word is a name.
    awaits: bool,
}

impl Spot<'_> {
    fn knows(&self, name: &str) -> bool {
        self.scopes.iter().any(|scope| scope.contains(name))
    }

    fn settle(&mut self) {
        let name = self.declares.as_mut().and_then(|own| own.name.take());
        if let (Some(name), Some(scope)) = (name, self.scopes.last_mut()) {
            scope.insert(name);
        }
    }
}

const SLOPES: [&str; 3] = ["dFdx", "dFdy", "fwidth"];

const READS: [&str; 5] = [
    "texture2D",
    "texture",
    "texture2DLodEXT",
    "texture2DLod",
    "textureLod",
];

impl<'a> Writer<'a> {
    fn new(shader: &'a Shader, is_toy: bool) -> Self {
        let slopes = (0..shader.tokens.len())
            .filter(|at| SLOPES.contains(&shader.text(*at)))
            .collect();
        let mut writer = Self {
            shader,
            is_toy,
            needy: HashSet::new(),
            uses: HashMap::new(),
            slopes,
            later: BTreeSet::new(),
        };
        writer.find_needy();
        writer
    }

    /// Finds the functions that need the shader's own variables, or call one
    /// that does.
    fn find_needy(&mut self) {
        let shader = self.shader;
        loop {
            let before = self.needy.len();
            for own in &shader.functions {
                let Some(body) = &own.body else { continue };
                let needs = body.clone().any(|at| {
                    let text = shader.text(at);
                    text.starts_with("gl_")
                        || text == "discard"
                        || SLOPES.contains(&text)
                        || shader.outputs.contains(text)
                        || shader.globals.iter().any(|own| &*own.name == text)
                        || (self.needy.contains(text) && shader.text(at + 1) == "(")
                });
                if needs || &*own.name == "main" || &*own.name == "mainImage" {
                    self.needy.insert(own.name.clone());
                }
            }
            if self.needy.len() == before {
                return;
            }
        }
    }

    fn write(mut self) -> Result<Translated, ShaderError> {
        let shader = self.shader;
        let start = if self.is_toy { "mainImage" } else { "main" };
        self.follow(start, &Pictures::new())?;
        let mut page = Page {
            text: self.header(),
            line: 1,
        };
        let mut has_prelude = false;
        for item in &shader.items {
            match item {
                Item::Keep(words) => {
                    let mut spot = Self::spot(&NO_PICTURES, "");
                    self.words(words.clone(), &mut spot, &mut page)?;
                }
                Item::Function(at) => {
                    let own = &shader.functions[*at];
                    if !has_prelude {
                        let prelude = self.prelude()?;
                        page.put(&prelude, own.line);
                        has_prelude = true;
                    }
                    for pictures in self.versions(own) {
                        self.function(own, &pictures, &mut page)?;
                    }
                }
            }
        }
        page.text.push('\n');
        page.text.push_str(&self.main()?);
        let mut code = page.text;
        // Only now is it known which of these were used.
        code.insert_str(0, &self.later());
        Ok(Translated {
            code,
            uniforms: shader.uniforms.clone(),
        })
    }

    fn spot<'s>(pictures: &'s Pictures, result: &'s str) -> Spot<'s> {
        Spot {
            pictures,
            result,
            scopes: vec![HashSet::new()],
            depth: 0,
            declares: None,
        }
    }

    /// The versions a function is written in: one for each set of pictures.
    fn versions(&self, own: &Function) -> Vec<Pictures> {
        let takes: Vec<_> = own
            .params
            .iter()
            .filter(|param| &*param.ty == "sampler2D")
            .filter_map(|param| param.name.clone())
            .collect();
        if takes.is_empty() {
            return vec![Pictures::new()];
        }
        let used = self.uses.get(&own.name).into_iter().flatten();
        used.filter(|pictures| pictures.len() == takes.len())
            .map(|pictures| {
                takes
                    .iter()
                    .cloned()
                    .zip(pictures.iter().cloned())
                    .collect()
            })
            .collect()
    }

    /// Finds which pictures functions are used with, starting from one.
    fn follow(&mut self, name: &str, pictures: &Pictures) -> Result<(), ShaderError> {
        let shader = self.shader;
        for own in shader.functions.iter().filter(|own| &*own.name == name) {
            let Some(body) = own.body.clone() else {
                continue;
            };
            for at in body {
                let called = &shader.tokens[at].text;
                let is_call = shader.text(at + 1) == "("
                    && at > 0
                    && shader.text(at - 1) != "."
                    && shader.functions.iter().any(|own| own.name == *called);
                if !is_call {
                    continue;
                }
                let given = self.pictures_given(called, at + 1, pictures)?;
                let is_new = self
                    .uses
                    .entry(called.clone())
                    .or_default()
                    .insert(given.clone());
                if is_new {
                    for own in shader.functions.iter().filter(|own| own.name == *called) {
                        let names = own
                            .params
                            .iter()
                            .filter(|param| &*param.ty == "sampler2D")
                            .filter_map(|param| param.name.clone());
                        let pictures = names.zip(given.iter().cloned()).collect();
                        self.follow(called, &pictures)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The pictures a call hands over, in order.
    fn pictures_given(
        &self,
        name: &str,
        open: usize,
        pictures: &Pictures,
    ) -> Result<Vec<Arc<str>>, ShaderError> {
        let shader = self.shader;
        let (args, _) = arguments(&shader.tokens, open)
            .ok_or_else(|| shader.error(open, "this bracket is never closed"))?;
        let own = shader.functions.iter().find(|own| {
            &*own.name == name
                && own.params.len() == args.len()
                && own.params.iter().any(|param| &*param.ty == "sampler2D")
        });
        let Some(own) = own else {
            return Ok(Vec::new());
        };
        own.params
            .iter()
            .zip(args)
            .filter(|(param, _)| &*param.ty == "sampler2D")
            .map(|(_, arg)| self.picture(arg, pictures))
            .collect()
    }

    /// The uniform a picture's name stands for.
    fn picture(&self, arg: Range<usize>, pictures: &Pictures) -> Result<Arc<str>, ShaderError> {
        let name = self.shader.text(arg.start);
        let known = pictures.get(name).cloned().or_else(|| {
            let mut all = self.shader.uniforms.iter();
            all.find(|own| &*own.name == name && &*own.ty == "sampler2D")
                .map(|own| own.code.clone())
        });
        known.filter(|_| arg.len() == 1).ok_or_else(|| {
            let message = format!("`{name}` isn't a `uniform sampler2D`");
            self.shader.error(arg.start, &message)
        })
    }

    /// What Skia needs before the first line: the values a shader takes.
    fn header(&self) -> String {
        let mut text = String::from("uniform float2 z_size; uniform float z_px; ");
        for own in &self.shader.uniforms {
            let code = &own.code;
            let _ = match (&*own.ty, own.count) {
                ("sampler2D", _) => write!(
                    text,
                    "uniform shader {code}; uniform float2 z_size_{code}; \
                     float4 z_read_{code}(float2 at) {{ \
                     return float4({code}.eval(float2(at.x, 1.0 - at.y) * z_size_{code})); }} "
                ),
                // Skia takes no yes or no from outside.
                ("bool", _) => write!(text, "uniform int {code}; "),
                (ty, 1) => write!(text, "uniform {ty} {code}; "),
                (ty, count) => write!(text, "uniform {ty} {code}[{count}]; "),
            };
        }
        text
    }

    /// What has to stand before the first function: the shader's own
    /// variables, and every function by name.
    fn prelude(&mut self) -> Result<String, ShaderError> {
        let shader = self.shader;
        let mut page = Page {
            text: "struct ZG { float4 at; float4 color; bool gone; int run;".into(),
            line: u32::MAX,
        };
        for own in &shader.globals {
            page.put(&own.ty, 0);
            page.put(&safe(&own.name), 0);
            let mut spot = Self::spot(&NO_PICTURES, "");
            self.words(own.size.clone(), &mut spot, &mut page)?;
            page.put(";", 0);
        }
        for at in 0..self.slopes.len() {
            page.put(&format!("float4 right{at}; float4 up{at};"), 0);
        }
        page.put("};", 0);
        for (at, place) in self.slopes.iter().enumerate() {
            page.put(&slope(at, shader.text(*place)), 0);
        }
        for own in &shader.functions {
            for pictures in self.versions(own) {
                self.head(own, &pictures, &mut page);
                page.put(";", 0);
            }
        }
        Ok(page.text)
    }

    /// The name and parameters of a function.
    fn head(&self, own: &Function, pictures: &Pictures, page: &mut Page) {
        page.put(&own.result, own.line);
        page.put(
            &Self::called(&own.name, &Self::order(own, pictures)),
            own.line,
        );
        page.put("(", own.line);
        let mut is_first = true;
        if self.needy.contains(&own.name) {
            page.put("inout ZG zg", own.line);
            is_first = false;
        }
        for param in own.params.iter().filter(|param| &*param.ty != "sampler2D") {
            if !is_first {
                page.put(",", own.line);
            }
            is_first = false;
            for at in param.words.clone() {
                let token = &self.shader.tokens[at];
                if PRECISION.contains(&&*token.text) {
                    continue;
                }
                let is_name = param.name.as_ref() == Some(&token.text);
                if is_name {
                    page.put(&safe(&token.text), token.line);
                } else {
                    page.put(&token.text, token.line);
                }
            }
        }
        page.put(")", own.line);
    }

    /// The pictures of a version, in the order of its parameters.
    fn order(own: &Function, pictures: &Pictures) -> Vec<Arc<str>> {
        own.params
            .iter()
            .filter_map(|param| pictures.get(param.name.as_ref()?).cloned())
            .collect()
    }

    /// What a function is called in the translation.
    fn called(name: &str, pictures: &[Arc<str>]) -> String {
        let mut called = if means_something(name) {
            format!("{name}_z")
        } else {
            name.to_owned()
        };
        for picture in pictures {
            let _ = write!(called, "_of_{picture}");
        }
        called
    }

    fn function(
        &mut self,
        own: &Function,
        pictures: &Pictures,
        page: &mut Page,
    ) -> Result<(), ShaderError> {
        let Some(body) = own.body.clone() else {
            return Ok(());
        };
        self.head(own, pictures, page);
        let mut spot = Self::spot(pictures, &own.result);
        let names = own.params.iter().filter_map(|param| param.name.clone());
        spot.scopes[0].extend(names);
        self.words(body, &mut spot, page)
    }

    /// Writes words out, with those Skia doesn't know put another way.
    fn words(
        &mut self,
        words: Range<usize>,
        spot: &mut Spot<'_>,
        page: &mut Page,
    ) -> Result<(), ShaderError> {
        let shader = self.shader;
        let mut at = words.start;
        while at < words.end {
            let token = &shader.tokens[at];
            let line = token.line;
            let is_part = at > 0 && shader.text(at - 1) == ".";
            if token.kind != Kind::Word || is_part {
                Self::sign(&token.text, spot);
                page.put(&token.text, line);
                at += 1;
                continue;
            }
            if PRECISION.contains(&&*token.text) {
                at += 1;
                continue;
            }
            if spot.declares.as_ref().is_some_and(|own| own.awaits) {
                if let Some(declares) = &mut spot.declares {
                    declares.awaits = false;
                    declares.name = Some(token.text.clone());
                }
                page.put(&safe(&token.text), line);
                at += 1;
                continue;
            }
            let next = shader.text(at + 1);
            if shader.is_type(at) && !spot.knows(&token.text) {
                let names_one = shader
                    .tokens
                    .get(at + 1)
                    .is_some_and(|next| next.kind == Kind::Word);
                if names_one {
                    spot.declares = Some(Declares {
                        depth: spot.depth,
                        name: None,
                        awaits: true,
                    });
                }
                page.put(&token.text, line);
                at += 1;
                continue;
            }
            at = if spot.knows(&token.text) || shader.constants.contains(&token.text) {
                page.put(&safe(&token.text), line);
                at + 1
            } else if next == "(" {
                self.call(at, spot, page)?
            } else {
                self.name(at, spot, page)?
            };
        }
        Ok(())
    }

    /// Keeps track of blocks and declarations.
    fn sign(sign: &str, spot: &mut Spot<'_>) {
        let at_level = spot
            .declares
            .as_ref()
            .is_some_and(|own| own.depth == spot.depth);
        match sign {
            "{" => {
                spot.scopes.push(HashSet::new());
                spot.depth += 1;
            }
            "}" => {
                spot.scopes.pop();
                spot.depth -= 1;
            }
            "(" | "[" => spot.depth += 1,
            ")" | "]" => spot.depth -= 1,
            "," if at_level => {
                spot.settle();
                if let Some(declares) = &mut spot.declares {
                    declares.awaits = true;
                }
            }
            ";" if at_level => {
                spot.settle();
                spot.declares = None;
            }
            _ => {}
        }
    }

    /// Writes a name that isn't one of the function's own.
    fn name(&mut self, at: usize, spot: &Spot<'_>, page: &mut Page) -> Result<usize, ShaderError> {
        let shader = self.shader;
        let token = &shader.tokens[at];
        let (text, line) = (&*token.text, token.line);
        if shader.globals.iter().any(|own| &*own.name == text) {
            page.put(&format!("zg.{}", safe(text)), line);
            return Ok(at + 1);
        }
        if let Some(own) = shader.uniforms.iter().find(|own| &*own.name == text) {
            match &*own.ty {
                "bool" => page.put(&format!("({} != 0)", own.code), line),
                "sampler2D" => {
                    let message = format!(
                        "a picture such as `{text}` can only be read, as in `texture2D({text}, uv)`"
                    );
                    return Err(shader.error(at, &message));
                }
                _ => page.put(&own.code, line),
            }
            return Ok(at + 1);
        }
        if shader.outputs.contains(text) {
            page.put("zg.color", line);
            return Ok(at + 1);
        }
        match text {
            "gl_FragColor" => page.put("zg.color", line),
            "gl_FragData" => {
                page.put("zg.color", line);
                return if shader.text(at + 1) == "[" {
                    shader.closed(at + 1)
                } else {
                    Ok(at + 1)
                };
            }
            "gl_FragCoord" => page.put("zg.at", line),
            "gl_FrontFacing" => page.put("true", line),
            "gl_PointCoord" => page.put("float2(0.5)", line),
            "discard" => {
                let leave = match spot.result {
                    "void" => "return;".to_owned(),
                    "bool" => "return false;".to_owned(),
                    ty => format!("return {ty}({});", if ty == "int" { "0" } else { "0.0" }),
                };
                page.put(&format!("{{ zg.gone = true; {leave} }}"), line);
                // Its own `;` would be one too many before an `else`.
                return Ok(at + 1 + usize::from(shader.text(at + 1) == ";"));
            }
            "while" | "do" => {
                return Err(shader.error(
                    at,
                    "loops have to count up to a fixed number, as in \
                     `for (int i = 0; i < 8; i++)`, with `break` to leave early",
                ));
            }
            _ => page.put(text, line),
        }
        Ok(at + 1)
    }

    /// Writes a call, and gives the place after what it wrote.
    fn call(
        &mut self,
        at: usize,
        spot: &mut Spot<'_>,
        page: &mut Page,
    ) -> Result<usize, ShaderError> {
        let shader = self.shader;
        let token = &shader.tokens[at];
        let (text, line) = (&*token.text, token.line);
        let open = at + 1;
        let is_own = shader.functions.iter().any(|own| &*own.name == text);
        if is_own {
            let given = self.pictures_given(text, open, spot.pictures)?;
            page.put(&Self::called(text, &given), line);
            page.put("(", line);
            let (args, end) = arguments(&shader.tokens, open)
                .ok_or_else(|| shader.error(open, "this bracket is never closed"))?;
            let mut is_first = true;
            if self.needy.contains(text) {
                page.put("zg", line);
                is_first = false;
            }
            for arg in args {
                let is_picture = !given.is_empty()
                    && arg.len() == 1
                    && self.picture(arg.clone(), spot.pictures).is_ok();
                if is_picture || arg.is_empty() {
                    continue;
                }
                if !is_first {
                    page.put(",", line);
                }
                is_first = false;
                self.inside(arg, spot, page)?;
            }
            page.put(")", shader.tokens[end - 1].line);
            return Ok(end);
        }
        let is_read = READS.contains(&text) || matches!(text, "textureSize" | "texelFetch");
        if is_read {
            return self.read(at, spot, page);
        }
        if SLOPES.contains(&text) {
            let place = self.slopes.iter().position(|slope| *slope == at);
            page.put(&format!("z_{text}{}(zg,", place.unwrap_or(0)), line);
            // Its bracket is written already.
            spot.depth += 1;
            return Ok(open + 1);
        }
        if let Some((name, _)) = LATER.iter().find(|(name, _)| *name == text) {
            self.later.insert(name);
            page.put(&format!("z_{name}"), line);
            return Ok(open);
        }
        if text == "sizeof" || text == "texture2DProj" || text == "textureCube" {
            let message = format!("`{text}` can't be used here");
            return Err(shader.error(at, &message));
        }
        self.name(at, spot, page)
    }

    /// Writes words that are inside a call. They declare nothing.
    fn inside(
        &mut self,
        words: Range<usize>,
        spot: &mut Spot<'_>,
        page: &mut Page,
    ) -> Result<(), ShaderError> {
        spot.depth += 1;
        let done = self.words(words, spot, page);
        spot.depth -= 1;
        done
    }

    /// Writes a look into a picture.
    fn read(
        &mut self,
        at: usize,
        spot: &mut Spot<'_>,
        page: &mut Page,
    ) -> Result<usize, ShaderError> {
        let shader = self.shader;
        let token = &shader.tokens[at];
        let line = token.line;
        let (args, end) = arguments(&shader.tokens, at + 1)
            .ok_or_else(|| shader.error(at, "this bracket is never closed"))?;
        let picture = self.picture(args[0].clone(), spot.pictures)?;
        if token.is("textureSize") {
            page.put(&format!("int2(z_size_{picture})"), line);
            return Ok(end);
        }
        let Some(place) = args.get(1).cloned() else {
            return Err(shader.error(at, "where to look in the picture is missing"));
        };
        if token.is("texelFetch") {
            page.put(&format!("z_read_{picture}((float2("), line);
            self.inside(place, spot, page)?;
            page.put(&format!(") + 0.5) / z_size_{picture})"), line);
            return Ok(end);
        }
        page.put(&format!("z_read_{picture}("), line);
        // How blurred a copy to read, which may come after, isn't up to
        // shaders in Skia.
        self.inside(place, spot, page)?;
        page.put(")", shader.tokens[end - 1].line);
        Ok(end)
    }

    /// Newer functions the shader used.
    fn later(&self) -> String {
        let mut text = String::new();
        for (name, sum) in LATER.iter().filter(|(name, _)| self.later.contains(name)) {
            for ty in ["float", "float2", "float3", "float4"] {
                let _ = write!(text, "{ty} z_{name}({ty} x) {{ return {sum}; }} ");
            }
        }
        text
    }

    /// What Skia runs: it sets everything up and starts the shader.
    fn main(&mut self) -> Result<String, ShaderError> {
        let shader = self.shader;
        let mut page = Page {
            text: "void z_start(inout ZG zg, float2 at) { \
                   zg.at = float4(at.x, z_size.y - at.y, 0.0, 1.0); \
                   zg.color = float4(0.0); zg.gone = false;"
                .into(),
            line: u32::MAX,
        };
        for own in &shader.globals {
            let name = safe(&own.name);
            match &own.start {
                Start::Place => {
                    page.put(&format!("zg.{name} = zg.at.xy / z_size;"), 0);
                }
                Start::Words(words) => {
                    page.put(&format!("zg.{name} ="), 0);
                    let mut spot = Self::spot(&NO_PICTURES, "");
                    self.words(words.clone(), &mut spot, &mut page)?;
                    page.put(";", 0);
                }
                Start::Nothing => {
                    if own.size.is_empty()
                        && let Some(zero) = zero(&own.ty)
                    {
                        page.put(&format!("zg.{name} = {zero};"), 0);
                    }
                }
            }
        }
        page.put("}", 0);
        let run = if self.is_toy {
            "{ float4 color = float4(0.0, 0.0, 0.0, 1.0); mainImage(zg, color, zg.at.xy); \
             zg.color = float4(color.rgb, 1.0); }"
        } else {
            "main_z(zg);"
        };
        page.put("half4 main(float2 at) { ZG zg;", 0);
        if !self.slopes.is_empty() {
            for place in 0..self.slopes.len() {
                page.put(
                    &format!("zg.right{place} = float4(0.0); zg.up{place} = float4(0.0);"),
                    0,
                );
            }
            page.put(
                &format!(
                    "zg.run = 1; z_start(zg, at + float2(z_px, 0.0)); {run} \
                     zg.run = 2; z_start(zg, at - float2(0.0, z_px)); {run}"
                ),
                0,
            );
        }
        page.put(
            &format!(
                "zg.run = 0; z_start(zg, at); {run} \
                 return zg.gone ? half4(0.0) : half4(clamp(zg.color, 0.0, 1.0)); }}"
            ),
            0,
        );
        Ok(page.text)
    }
}

static NO_PICTURES: std::sync::LazyLock<Pictures> = std::sync::LazyLock::new(HashMap::new);

/// Nothing, as a value of some type.
fn zero(ty: &str) -> Option<String> {
    Some(match ty {
        "bool" => "false".into(),
        "int" => "0".into(),
        "float" => "0.0".into(),
        "bvec2" | "bvec3" | "bvec4" => format!("{ty}(false)"),
        "ivec2" | "ivec3" | "ivec4" => format!("{ty}(0)"),
        "vec2" | "vec3" | "vec4" | "mat2" | "mat3" | "mat4" => format!("{ty}(0.0)"),
        _ => return None,
    })
}

/// The function that works out how fast one value changes from pixel to pixel.
/// The first runs keep what it is beside the pixel for the last.
fn slope(at: usize, name: &str) -> String {
    let mut text = String::new();
    for (ty, parts) in [
        ("float", "x"),
        ("float2", "xy"),
        ("float3", "xyz"),
        ("float4", "xyzw"),
    ] {
        let keep = format!(
            "if (zg.run == 1) {{ zg.right{at}.{parts} = v; }} \
             if (zg.run == 2) {{ zg.up{at}.{parts} = v; }}"
        );
        let right = format!("zg.right{at}.{parts} - v");
        let up = format!("zg.up{at}.{parts} - v");
        let sum = match name {
            "dFdx" => right,
            "dFdy" => up,
            _ => format!("abs({right}) + abs({up})"),
        };
        let _ = write!(
            text,
            "{ty} z_{name}{at}(inout ZG zg, {ty} v) {{ {keep} return {sum}; }} "
        );
    }
    text
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;
