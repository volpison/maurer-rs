// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Draws a mesh with OpenGL 2.1 or OpenGL ES 2.0, or newer, into whatever viewport is current.

use glam::{DMat4, DVec3};
use glow::HasContext;
use maurer_geom::Vertex;

const VERTEX: &str = "
uniform mat4 matrix;
IN vec3 position;
IN vec3 normal;
OUT float facing;
void main() {
    facing = max(dot(normal, normalize(vec3(0.4, -0.7, 0.6))), 0.0);
    gl_Position = matrix * vec4(position, 1.0);
}
";
const FRAGMENT: &str = "
IN float facing;
void main() {
    COLOUR = vec4(vec3(0.82, 0.76, 0.68) * (0.45 + 0.55 * facing), 1.0);
}
";

/// The kinds of shader language, so that one source serves old and new OpenGL and OpenGL ES.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dialect {
    Desktop150,
    Desktop120,
    Es300,
    Es100,
}

impl Dialect {
    /// None when the context is too old. `embedded` means OpenGL ES, which window
    /// toolkits fall back to when they cannot get desktop OpenGL.
    fn of(embedded: bool, major: u32, minor: u32) -> Option<Self> {
        match (embedded, (major, minor)) {
            (false, v) if v >= (3, 2) => Some(Self::Desktop150),
            (false, v) if v >= (2, 1) => Some(Self::Desktop120),
            (true, v) if v >= (3, 0) => Some(Self::Es300),
            (true, v) if v >= (2, 0) => Some(Self::Es100),
            _ => None,
        }
    }

    /// The first lines of a shader.
    fn header(self, fragment: bool) -> &'static str {
        match (self, fragment) {
            (Self::Desktop150, false) => "#version 150\n#define IN in\n#define OUT out\n",
            (Self::Desktop150, true) => "#version 150\n#define IN in\nout vec4 COLOUR;\n",
            (Self::Desktop120, false) => {
                "#version 120\n#define IN attribute\n#define OUT varying\n"
            }
            (Self::Desktop120, true) => {
                "#version 120\n#define IN varying\n#define COLOUR gl_FragColor\n"
            }
            (Self::Es300, false) => "#version 300 es\n#define IN in\n#define OUT out\n",
            (Self::Es300, true) => {
                "#version 300 es\nprecision mediump float;\n#define IN in\nout vec4 COLOUR;\n"
            }
            (Self::Es100, false) => "#version 100\n#define IN attribute\n#define OUT varying\n",
            (Self::Es100, true) => {
                "#version 100\nprecision mediump float;\n#define IN varying\n#define COLOUR gl_FragColor\n"
            }
        }
    }
}

/// The first lines of a shader for this context, or why the context is too old.
/// The source after them says IN, OUT and, for the pixel colour, COLOUR.
pub fn shader_header(gl: &glow::Context, fragment: bool) -> Result<&'static str, String> {
    let version = gl.version();
    let (major, minor) = (version.major, version.minor);
    match Dialect::of(version.is_embedded, major, minor) {
        Some(dialect) => Ok(dialect.header(fragment)),
        None => {
            let es = if version.is_embedded { " ES" } else { "" };
            Err(format!(
                "OpenGL 2.1 or OpenGL ES 2.0 is needed, found OpenGL{es} {major}.{minor}"
            ))
        }
    }
}

/// Whether vertex arrays exist. Old versions may offer them as an extension, and
/// interface toolkits use them when they do; drawing without one of your own would
/// then change theirs.
pub fn has_vertex_arrays(gl: &glow::Context) -> bool {
    // Both OpenGL and OpenGL ES have them from 3.0.
    let extensions = gl.supported_extensions();
    gl.version().major >= 3
        || extensions.contains("GL_ARB_vertex_array_object")
        || extensions.contains("GL_OES_vertex_array_object")
}

/// The OpenGL objects of the 3D view. Call [Renderer::destroy] before the context goes.
pub struct Renderer {
    program: glow::Program,
    buffer: glow::Buffer,
    /// None where the driver has no vertex arrays at all.
    array: Option<glow::VertexArray>,
    count: i32,
    /// The graphics card works in single precision, so the mesh is sent around this point.
    origin: DVec3,
}

impl Renderer {
    /// The error text comes from the driver; it is for a log, not for the user.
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
            gl.bind_attrib_location(program, 1, "normal");
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            let array = if has_vertex_arrays(gl) {
                Some(gl.create_vertex_array()?)
            } else {
                None
            };
            Ok(Self {
                program,
                buffer: gl.create_buffer()?,
                array,
                count: 0,
                origin: DVec3::ZERO,
            })
        }
    }

    pub fn upload(&mut self, gl: &glow::Context, mesh: &[Vertex]) {
        self.origin = mesh
            .first()
            .map_or(DVec3::ZERO, |v| DVec3::new(v[0], v[1], v[2]));
        let origin = self.origin.to_array();
        let mut data = Vec::with_capacity(mesh.len() * 6 * size_of::<f32>());
        for vertex in mesh {
            for (i, value) in vertex.iter().enumerate() {
                let shift = origin.get(i).copied().unwrap_or(0.0);
                data.extend_from_slice(&((value - shift) as f32).to_ne_bytes());
            }
        }
        self.count = i32::try_from(mesh.len()).unwrap_or(0);
        // SAFETY: the buffer was made on this context, and the slice outlives the call.
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }

    /// Draw over the current viewport. `matrix` goes from the building to the screen.
    /// Only the depth is cleared, so the background is the caller's.
    pub fn paint(&self, gl: &glow::Context, matrix: DMat4) {
        let matrix = (matrix * DMat4::from_translation(self.origin)).as_mat4();
        // SAFETY: all objects were made on this context; the count matches the buffer.
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(true);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(
                gl.get_uniform_location(self.program, "matrix").as_ref(),
                false,
                &matrix.to_cols_array(),
            );
            if self.array.is_some() {
                gl.bind_vertex_array(self.array);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            for location in [0, 1] {
                gl.enable_vertex_attrib_array(location);
                let offset = location as i32 * 12;
                gl.vertex_attrib_pointer_f32(location, 3, glow::FLOAT, false, 24, offset);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, self.count);
            for location in [0, 1] {
                gl.disable_vertex_attrib_array(location);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            if self.array.is_some() {
                gl.bind_vertex_array(None);
            }
            gl.use_program(None);
            gl.disable(glow::DEPTH_TEST);
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        // SAFETY: the objects are not used after this.
        unsafe {
            gl.delete_program(self.program);
            gl.delete_buffer(self.buffer);
            if let Some(array) = self.array {
                gl.delete_vertex_array(array);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Dialect;

    #[test]
    fn every_supported_context_gets_its_shader_language() {
        assert_eq!(Dialect::of(false, 4, 6), Some(Dialect::Desktop150));
        assert_eq!(Dialect::of(false, 3, 1), Some(Dialect::Desktop120));
        assert_eq!(Dialect::of(false, 2, 1), Some(Dialect::Desktop120));
        assert_eq!(Dialect::of(true, 3, 2), Some(Dialect::Es300));
        assert_eq!(Dialect::of(true, 2, 0), Some(Dialect::Es100));
        assert_eq!(Dialect::of(false, 2, 0), None);
        assert_eq!(Dialect::of(true, 1, 1), None);
    }
}
