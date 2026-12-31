// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The window and its OpenGL context.

use std::ffi::CString;
use std::num::NonZeroU32;

use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::NotCurrentGlContext;
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::Window;

/// Fields are dropped in this order: the context goes before its window.
pub struct GlView {
    pub gl: glow::Context,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    pub window: Window,
}

/// Prefer 4x anti-aliasing, or the closest the graphics chip offers below it.
fn rank(config: &Config) -> (bool, u8) {
    let samples = config.num_samples();
    (samples <= 4, samples)
}

impl GlView {
    pub fn new(event_loop: &ActiveEventLoop) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("Maurer")
            .with_inner_size(LogicalSize::new(1000.0, 700.0))
            // Narrower than this, the controls of the toolbar would not all be reachable.
            .with_min_inner_size(LogicalSize::new(600.0, 300.0));
        let (window, config) = DisplayBuilder::new()
            .with_window_attributes(Some(attributes))
            .build(
                event_loop,
                ConfigTemplateBuilder::new().with_depth_size(24),
                |configs| {
                    // Drivers list their better configurations first, so keep the first
                    // of equals: a later one may even swap red and blue.
                    #[allow(clippy::expect_used)] // caught in main, like any driver failure
                    configs
                        .reduce(|best, next| {
                            if rank(&next) > rank(&best) {
                                next
                            } else {
                                best
                            }
                        })
                        .expect("no OpenGL configuration is offered")
                },
            )
            .map_err(|error| error.to_string())?;
        let window = window.ok_or("no window was made")?;
        let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let display = config.display();

        // Desktop OpenGL, else OpenGL ES, else an old desktop OpenGL.
        let apis = [
            ContextApi::OpenGl(None),
            ContextApi::Gles(None),
            ContextApi::OpenGl(Some(Version::new(2, 1))),
        ];
        let mut context = Err("no OpenGL context".to_owned());
        for api in apis {
            let wanted = ContextAttributesBuilder::new()
                .with_context_api(api)
                .build(Some(handle));
            // SAFETY: the window handle stays valid while the window lives.
            context = unsafe { display.create_context(&config, &wanted) }
                .map_err(|error| error.to_string());
            if context.is_ok() {
                break;
            }
        }
        let context = context?;

        let attributes = window
            .build_surface_attributes(Default::default())
            .map_err(|error| error.to_string())?;
        // SAFETY: the attributes were made from this window.
        let surface = unsafe { display.create_window_surface(&config, &attributes) }
            .map_err(|error| error.to_string())?;
        let context = context
            .make_current(&surface)
            .map_err(|error| error.to_string())?;
        // Not every system can wait for the screen; drawing still works then.
        if let Err(error) = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN))
        {
            eprintln!("{error}");
        }
        // SAFETY: the context is current, and the addresses come from its display.
        let gl = unsafe {
            glow::Context::from_loader_function_cstr(|name: &std::ffi::CStr| {
                display.get_proc_address(&CString::from(name))
            })
        };
        Ok(Self {
            gl,
            surface,
            context,
            window,
        })
    }

    pub fn resize(&self, width: u32, height: u32) {
        if let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) {
            self.surface.resize(&self.context, width, height);
        }
    }

    pub fn present(&self) {
        self.window.pre_present_notify();
        if let Err(error) = self.surface.swap_buffers(&self.context) {
            eprintln!("{error}");
        }
    }
}
