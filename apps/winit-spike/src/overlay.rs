// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Puts the picture of the interface over the whole window.

use glow::HasContext;
use maurer_render::{has_vertex_arrays, shader_header};

const VERTEX: &str = "
IN vec2 position;
OUT vec2 place;
void main() {
    place = vec2(position.x + 1.0, 1.0 - position.y) / 2.0;
    gl_Position = vec4(position, 0.0, 1.0);
}
";
const FRAGMENT: &str = "
uniform sampler2D picture;
IN vec2 place;
#if __VERSION__ == 100 || __VERSION__ == 120
#define texture texture2D
#endif
void main() {
    COLOUR = texture(picture, place);
}
";

pub struct Overlay {
    program: glow::Program,
    corners: glow::Buffer,
    array: Option<glow::VertexArray>,
    texture: glow::Texture,
}

impl Overlay {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: plain OpenGL calls on a current context, with objects made here.
        unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, FRAGMENT),
            ] {
                let shader = gl.create_shader(kind)?;
                let head = shader_header(gl, kind == glow::FRAGMENT_SHADER)?;
                gl.shader_source(shader, &format!("{head}{source}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader); // freed together with the program
            }
            gl.bind_attrib_location(program, 0, "position");
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            let array = if has_vertex_arrays(gl) {
                Some(gl.create_vertex_array()?)
            } else {
                None
            };
            let corners = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(corners));
            let square: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
            let bytes: Vec<u8> = square.iter().flat_map(|v| v.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Ok(Self {
                program,
                corners,
                array,
                texture,
            })
        }
    }

    /// `pixels` are rows of premultiplied RGBA from the top.
    pub fn upload(&self, gl: &glow::Context, width: u32, height: u32, pixels: &[u8]) {
        assert_eq!(pixels.len(), width as usize * height as usize * 4);
        // SAFETY: the slice is exactly as long as the size says, checked above.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );
        }
    }

    pub fn paint(&self, gl: &glow::Context) {
        // SAFETY: all objects were made on this context.
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if self.array.is_some() {
                gl.bind_vertex_array(self.array);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.corners));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.disable_vertex_attrib_array(0);
            if self.array.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        // SAFETY: the objects are not used after this.
        unsafe {
            gl.delete_program(self.program);
            gl.delete_buffer(self.corners);
            gl.delete_texture(self.texture);
            if let Some(array) = self.array {
                gl.delete_vertex_array(array);
            }
        }
    }
}
