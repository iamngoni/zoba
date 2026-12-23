//
//  Zoba
//  mod.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shaders: small programs that work out the colour of every pixel.
//!
//! They are written in GLSL as browsers run it (WebGL 1), so one made for
//! pen.dev, `ShaderToy` or a web page works. Notes in comments say what each
//! value is for; see [`about`]. A shader in Skia's own language, SkSL, works
//! too.

mod about;
mod field;
mod glsl;
mod translate;

use std::{fmt, sync::Arc};

use skia_safe::{RuntimeEffect, Shader, runtime_effect::RuntimeShaderBuilder};
use zoba_file::{Color, Input, Inputs, Real};

pub(crate) use self::field::{Fields, measured};
use self::{
    about::{Notes, Role, color_parts},
    glsl::{Kind, Token},
    translate::Uniform,
};

/// Why a shader can't run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderError {
    /// The line that is wrong, counted from 1.
    pub line: Option<u32>,
    /// What is wrong with it.
    pub message: String,
}

impl ShaderError {
    fn at(line: u32, message: &str) -> Self {
        Self {
            line: Some(line),
            message: message.to_owned(),
        }
    }
}

impl fmt::Display for ShaderError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(to, "line {line}: {}", self.message),
            None => to.write_str(&self.message),
        }
    }
}

impl std::error::Error for ShaderError {}

/// A value people can set on a shader.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderInput {
    /// Its name in the shader.
    pub name: Arc<str>,
    /// What to call it in front of people.
    pub label: String,
    /// What goes in it.
    pub kind: InputKind,
    /// What it is when nobody sets it.
    pub default: Option<Input>,
}

/// What goes in an input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputKind {
    /// A number, perhaps between two others.
    Number {
        /// The least it makes sense to set.
        min: Option<f32>,
        /// The most.
        max: Option<f32>,
        /// Whether it is a count.
        whole: bool,
    },
    /// On or off.
    Toggle,
    /// A colour.
    Color {
        /// Whether it can be see-through.
        alpha: bool,
    },
    /// This many numbers.
    Numbers(usize),
    /// A picture.
    Picture,
}

/// Reads a shader and gives the values it takes.
///
/// # Errors
///
/// When it can't run, with the first thing that is wrong.
pub fn shader_inputs(source: &str) -> Result<Vec<ShaderInput>, ShaderError> {
    let program = Program::new(source)?;
    Ok(program.values.iter().filter_map(Value::input).collect())
}

/// Something a shader is given each time it runs.
#[derive(Clone, Debug)]
struct Value {
    uniform: Uniform,
    notes: Notes,
    role: Option<Role>,
}

impl Value {
    fn is_picture(&self) -> bool {
        matches!(&*self.uniform.ty, "sampler2D" | "shader")
    }

    /// How many numbers it is made of.
    fn size(&self) -> usize {
        let one = match &*self.uniform.ty {
            "vec2" | "ivec2" | "bvec2" | "float2" | "int2" => 2,
            "vec3" | "ivec3" | "bvec3" | "float3" | "int3" | "half3" => 3,
            "vec4" | "ivec4" | "bvec4" | "float4" | "int4" | "half4" | "mat2" | "float2x2" => 4,
            "mat3" | "float3x3" => 9,
            "mat4" | "float4x4" => 16,
            _ => 1,
        };
        one * self.uniform.count
    }

    fn is_whole(&self) -> bool {
        self.uniform.ty.starts_with("int")
            || self.uniform.ty.starts_with("ivec")
            || &*self.uniform.ty == "bool"
    }

    /// How it is shown to people. `None` for what Zoba fills in itself.
    fn input(&self) -> Option<ShaderInput> {
        if self.role.is_some() {
            return None;
        }
        let (size, notes) = (self.size(), &self.notes);
        let kind = match &*self.uniform.ty {
            "sampler2D" | "shader" => InputKind::Picture,
            "bool" => InputKind::Toggle,
            _ if notes.is_color && matches!(size, 3 | 4) => InputKind::Color { alpha: size == 4 },
            _ if size == 1 => InputKind::Number {
                min: notes.min,
                max: notes.max,
                whole: self.is_whole(),
            },
            _ => InputKind::Numbers(size),
        };
        let numbers = notes.numbers();
        let default = match kind {
            _ if notes.default.is_none() => None,
            InputKind::Toggle => Some(Input::Toggle(numbers.first().is_some_and(|on| *on != 0.0))),
            InputKind::Color { .. } => {
                let part = |at: usize| {
                    let part = numbers.get(at).copied().unwrap_or(1.0);
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "clamped to a byte"
                    )]
                    let part = (part.clamp(0.0, 1.0) * 255.0).round() as u8;
                    part
                };
                let color = Color {
                    r: part(0),
                    g: part(1),
                    b: part(2),
                    a: if size == 4 { part(3) } else { 255 },
                };
                Some(Input::Text(color.to_string().into()))
            }
            InputKind::Number { .. } => numbers
                .first()
                .and_then(|one| real(*one))
                .map(Input::Number),
            InputKind::Numbers(_) => Some(Input::Numbers(
                numbers.iter().filter_map(|one| real(*one)).collect(),
            )),
            InputKind::Picture => notes
                .default
                .as_deref()
                .map(|text| Input::Text(text.into())),
        };
        Some(ShaderInput {
            label: notes
                .label
                .clone()
                .unwrap_or_else(|| label(&self.uniform.name)),
            name: self.uniform.name.clone(),
            kind,
            default,
        })
    }

    /// The numbers it is given, as many as it takes.
    fn numbers(&self, inputs: &Inputs) -> Vec<f32> {
        let given = inputs
            .iter()
            .find(|(name, _)| ***name == *self.uniform.name)
            .map(|(_, input)| match input {
                Input::Number(one) => vec![one.to_f32()],
                Input::Toggle(on) => vec![f32::from(u8::from(*on))],
                Input::Numbers(many) => many.iter().map(|one| one.to_f32()).collect(),
                Input::Text(text) => match text.parse::<Color>() {
                    Ok(color) => color_parts(color).to_vec(),
                    Err(_) => text.parse().map_or_default(|one| vec![one]),
                },
                Input::Var(_) => Vec::new(),
            })
            .filter(|numbers| !numbers.is_empty());
        let mut numbers = given.unwrap_or_else(|| self.notes.numbers());
        let size = self.size();
        if let ([one], true) = (numbers.as_slice(), size > 1) {
            // `0.5` for three numbers means all three, as `vec3(0.5)` does.
            numbers = vec![*one; size];
        }
        numbers.resize(size, 0.0);
        numbers
    }
}

fn real(number: f32) -> Option<Real> {
    Real::new(f64::from(number))
}

/// A name for people, made from one for code: `u_dotSize` is "Dot size".
fn label(name: &str) -> String {
    let name = name.strip_prefix("u_").unwrap_or(name);
    let mut label = String::new();
    for letter in name.chars() {
        if letter == '_' {
            label.push(' ');
        } else if letter.is_uppercase() && !label.is_empty() {
            label.push(' ');
            label.extend(letter.to_lowercase());
        } else if label.is_empty() {
            label.extend(letter.to_uppercase());
        } else {
            label.push(letter);
        }
    }
    label
}

/// A picture for a shader to read, and its size in the units it is read in.
#[derive(Clone)]
pub(crate) struct Sheet {
    pub shader: Shader,
    pub size: (f32, f32),
}

/// The moment a shader runs in.
pub(crate) struct Moment<'a> {
    pub inputs: &'a Inputs,
    /// The size of the layer.
    pub size: (f32, f32),
    /// How long a pixel is, in the units of the layer.
    pub pixel: f32,
    pub time: f32,
    /// Where the pointer is, from the top left of the layer.
    pub pointer: Option<(f32, f32)>,
}

/// Which picture a shader asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted<'a> {
    /// The layer as drawn so far.
    Object,
    /// What is behind the layer.
    Backdrop,
    /// How far each place is from its edge.
    Field,
    /// One from the design, by its ID.
    Asset(&'a str),
    /// Nothing was chosen.
    Nothing,
}

/// A shader that is ready to run.
#[derive(Debug)]
pub(crate) struct Program {
    effect: RuntimeEffect,
    values: Vec<Value>,
    /// Whether it was GLSL, where Zoba adds values of its own.
    is_glsl: bool,
}

impl Program {
    pub fn new(source: &str) -> Result<Self, ShaderError> {
        let tokens = glsl::read(source)?;
        let is_glsl = !is_sksl(&tokens);
        let (code, uniforms) = if is_glsl {
            let translated = translate::translate(tokens)?;
            (translated.code, translated.uniforms)
        } else {
            (source.to_owned(), sksl_uniforms(&tokens))
        };
        let effect =
            RuntimeEffect::make_for_shader(&code, None).map_err(|error| explained(&error))?;
        let notes = about::notes(source);
        let values = uniforms
            .into_iter()
            .map(|uniform| {
                let notes = notes
                    .iter()
                    .find(|(name, _)| **name == *uniform.name)
                    .map_or_default(|(_, notes)| notes.clone());
                let role = notes.role(&uniform.name);
                Value {
                    uniform,
                    notes,
                    role,
                }
            })
            .collect();
        Ok(Self {
            effect,
            values,
            is_glsl,
        })
    }

    /// Whether it changes with time.
    pub fn moves(&self) -> bool {
        self.has(Role::Time)
    }

    /// Whether it follows the pointer.
    pub fn follows(&self) -> bool {
        self.has(Role::Pointer)
    }

    fn has(&self, role: Role) -> bool {
        self.values.iter().any(|value| value.role == Some(role))
    }

    /// What it calls the picture of what is behind the layer.
    pub fn backdrop(&self, inputs: &Inputs) -> Option<&str> {
        self.picture(Wanted::Backdrop, inputs)
    }

    /// What it calls the picture of the layer itself.
    pub fn object(&self, inputs: &Inputs) -> Option<&str> {
        self.picture(Wanted::Object, inputs)
    }

    fn picture(&self, wanted: Wanted<'_>, inputs: &Inputs) -> Option<&str> {
        self.values
            .iter()
            .find(|value| value.is_picture() && value.wanted(inputs) == wanted)
            .map(|value| &*value.uniform.code)
    }

    /// Sets everything it takes. `picture` finds the pictures. One that isn't
    /// found is left out, and reads as nothing.
    pub fn ready(
        &self,
        moment: &Moment<'_>,
        mut picture: impl FnMut(Wanted<'_>) -> Option<Sheet>,
    ) -> RuntimeShaderBuilder {
        let mut builder = RuntimeShaderBuilder::new(self.effect.clone());
        let (w, h) = moment.size;
        // Skia refuses only what the effect doesn't have, which is fine: it
        // drops what a shader never reads.
        if self.is_glsl {
            let _ = builder.set_uniform_float("z_size", &[w, h]);
            let _ = builder.set_uniform_float("z_px", &[moment.pixel]);
        }
        for value in &self.values {
            let code = &*value.uniform.code;
            if value.is_picture() {
                let sheet = picture(value.wanted(moment.inputs));
                let size = sheet.as_ref().map_or((w, h), |sheet| sheet.size);
                if self.is_glsl {
                    let name = format!("z_size_{code}");
                    let _ = builder.set_uniform_float(name, &[size.0, size.1]);
                }
                let _ = builder.set_child(code, sheet.map(|sheet| sheet.shader.into()));
                continue;
            }
            let size = value.size();
            let mut numbers = match value.role {
                Some(Role::Size) => vec![w, h, 1.0, 1.0],
                Some(Role::Time) => vec![moment.time],
                Some(Role::Pointer) => {
                    let (x, y) = moment.pointer.unwrap_or((w / 2.0, h / 2.0));
                    let y = if self.is_glsl { h - y } else { y };
                    vec![x, y, 0.0, 0.0]
                }
                _ => value.numbers(moment.inputs),
            };
            numbers.resize(size, 0.0);
            if value.is_whole() {
                #[expect(clippy::cast_possible_truncation, reason = "a count")]
                let whole: Vec<_> = numbers.iter().map(|one| one.round() as i32).collect();
                let _ = builder.set_uniform_int(code, &whole);
            } else {
                let _ = builder.set_uniform_float(code, &numbers);
            }
        }
        builder
    }
}

impl Value {
    fn wanted<'a>(&'a self, inputs: &'a Inputs) -> Wanted<'a> {
        match self.role {
            Some(Role::Object) => return Wanted::Object,
            Some(Role::Backdrop) => return Wanted::Backdrop,
            Some(Role::Field) => return Wanted::Field,
            _ => {}
        }
        let given = inputs
            .iter()
            .find(|(name, _)| ***name == *self.uniform.name)
            .and_then(|(_, input)| match input {
                Input::Text(text) => Some(&**text),
                _ => None,
            });
        match given.or(self.notes.default.as_deref()).map(str::trim) {
            Some("object" | "pencil:object") => Wanted::Object,
            Some("backdrop" | "pencil:background") => Wanted::Backdrop,
            Some(id) if !id.is_empty() => Wanted::Asset(id),
            // What ShaderToy calls its first channel is what it is about.
            _ if &*self.uniform.name == "iChannel0" => Wanted::Object,
            _ => Wanted::Nothing,
        }
    }
}

/// Whether the shader starts the way Skia's own do: `half4 main(float2 at)`.
fn is_sksl(tokens: &[Token]) -> bool {
    tokens.windows(5).any(|words| {
        words[0].kind == Kind::Word
            && !words[0].is("void")
            && words[1].is("main")
            && words[2].is("(")
            && (words[3].is("float2") || words[3].is("vec2") || words[3].is("half2"))
    })
}

fn sksl_uniforms(tokens: &[Token]) -> Vec<Uniform> {
    tokens
        .split(|token| token.is(";"))
        .filter_map(|words| {
            let start = words.iter().position(|word| word.is("uniform"))?;
            let words: Vec<_> = words[start + 1..]
                .iter()
                .filter(|word| !matches!(&*word.text, "layout" | "(" | ")" | "color" | "highp"))
                .collect();
            let (ty, name) = (words.first()?, words.get(1)?);
            let count = match words.get(2) {
                Some(open) if open.is("[") => words.get(3)?.text.parse().ok()?,
                _ => 1,
            };
            Some(Uniform {
                name: name.text.clone(),
                code: name.text.clone(),
                ty: ty.text.clone(),
                count,
            })
        })
        .collect()
}

/// The first thing Skia says is wrong, in the words of the shader.
fn explained(error: &str) -> ShaderError {
    let first = error
        .lines()
        .find_map(|line| line.strip_prefix("error: "))
        .unwrap_or(error)
        .trim();
    let (line, message) = match first.split_once(": ") {
        Some((line, message)) if line.parse::<u32>().is_ok() => (line.parse().ok(), message),
        _ => (None, first),
    };
    let message = message
        .replace("zg.at", "gl_FragCoord")
        .replace("zg.color", "gl_FragColor")
        .replace("zg.", "")
        .replace("main_z", "main")
        .replace("_z'", "'")
        .replace('\'', "`");
    ShaderError { line, message }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
