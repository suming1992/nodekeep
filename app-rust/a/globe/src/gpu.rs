use crate::geometry::{self, routes};
use js_sys::{Date, Float32Array};
use scene::Scene;
use std::f32::consts::TAU;
use wasm_bindgen::JsValue;
use web_sys::{ImageBitmap, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation};

#[derive(Clone, Copy)]
pub struct View {
    pub center: [f32; 2],
    pub scale: [f32; 2],
    pub flat: bool,
    pub simple: bool,
    pub dark: bool,
    pub pixel_ratio: f32,
}

struct Uniforms {
    center: Option<WebGlUniformLocation>,
    scale: Option<WebGlUniformLocation>,
    world: Option<WebGlUniformLocation>,
    layers: Option<WebGlUniformLocation>,
    sun: Option<WebGlUniformLocation>,
    flat: Option<WebGlUniformLocation>,
    simple: Option<WebGlUniformLocation>,
    dark: Option<WebGlUniformLocation>,
    point_size: Option<WebGlUniformLocation>,
}

pub struct Gpu {
    gl: Gl,
    program: WebGlProgram,
    buffers: Vec<(WebGlBuffer, i32)>,
    textures: Vec<WebGlTexture>,
    uniforms: Uniforms,
    sun: [f32; 3],
    minute: f64,
    plane_center: Option<f32>,
}

fn shader(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, JsValue> {
    let shader = gl.create_shader(kind).ok_or("WebGL2 shader allocation failed")?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS).as_bool() == Some(true) {
        return Ok(shader);
    }
    let info = gl.get_shader_info_log(&shader).unwrap_or_default();
    gl.delete_shader(Some(&shader));
    Err(JsValue::from_str(&info))
}

fn program(gl: &Gl) -> Result<WebGlProgram, JsValue> {
    let vertex = shader(gl, Gl::VERTEX_SHADER, include_str!("earth.vert"))?;
    let result = shader(gl, Gl::FRAGMENT_SHADER, include_str!("earth.frag"));
    let fragment = match result {
        Ok(fragment) => fragment,
        Err(error) => {
            gl.delete_shader(Some(&vertex));
            return Err(error);
        }
    };
    let result = gl.create_program().ok_or("WebGL2 program allocation failed");
    if let Ok(program) = &result {
        gl.attach_shader(program, &vertex);
        gl.attach_shader(program, &fragment);
        gl.link_program(program);
        gl.detach_shader(program, &vertex);
        gl.detach_shader(program, &fragment);
    }
    gl.delete_shader(Some(&vertex));
    gl.delete_shader(Some(&fragment));
    let program = result?;
    if gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool() == Some(true) {
        return Ok(program);
    }
    let info = gl.get_program_info_log(&program).unwrap_or_default();
    gl.delete_program(Some(&program));
    Err(JsValue::from_str(&info))
}

impl Gpu {
    pub fn new(gl: Gl, scene: &Scene, images: &[ImageBitmap]) -> Result<Self, JsValue> {
        let program = program(&gl)?;
        let location = |name| gl.get_uniform_location(&program, name);
        let uniforms = Uniforms {
            center: location("center"), scale: location("scale"), world: location("world"),
            layers: location("layer"), sun: location("sun_direction"), flat: location("planar"),
            simple: location("simple"), dark: location("dark"), point_size: location("point_size"),
        };
        gl.use_program(Some(&program));
        for (unit, sampler) in ["earth_day", "earth_night", "earth_surface"].into_iter().enumerate() {
            gl.uniform1i(location(sampler).as_ref(), unit as i32);
        }
        gl.enable(Gl::DEPTH_TEST);
        let mut gpu = Self { gl, program, buffers: Vec::new(), textures: Vec::new(), uniforms, sun: [0.0; 3], minute: -1.0, plane_center: None };
        for data in [geometry::surface(), routes(scene, None), Vec::new(), geometry::markers(scene)] {
            let buffer = gpu.gl.create_buffer().ok_or("WebGL2 buffer allocation failed")?;
            gpu.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
            let typed = Float32Array::from(data.as_slice());
            gpu.gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &typed, Gl::STATIC_DRAW);
            gpu.buffers.push((buffer, (data.len() / 6) as i32));
        }
        for (unit, image) in images.iter().enumerate() {
            gpu.upload_texture(unit, image)?;
        }
        if gpu.gl.get_error() != Gl::NO_ERROR {
            return Err("WebGL2 resource upload failed".into());
        }
        Ok(gpu)
    }

    fn upload_texture(&mut self, unit: usize, image: &ImageBitmap) -> Result<(), JsValue> {
        let gl = &self.gl;
        let texture = gl.create_texture().ok_or("WebGL2 texture allocation failed")?;
        gl.active_texture(Gl::TEXTURE0 + unit as u32);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        self.textures.push(texture);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::REPEAT as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        gl.tex_image_2d_with_u32_and_u32_and_image_bitmap(
            Gl::TEXTURE_2D, 0, Gl::RGBA as i32, Gl::RGBA, Gl::UNSIGNED_BYTE, image,
        )?;
        gl.generate_mipmap(Gl::TEXTURE_2D);
        Ok(())
    }

    pub fn draw(&mut self, width: i32, height: i32, view: View, scene: &Scene) {
        let gl = &self.gl;
        if view.flat && self.plane_center != Some(view.center[0]) {
            let data = routes(scene, Some(view.center[0]));
            let (buffer, size) = &mut self.buffers[2];
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(buffer));
            let typed = Float32Array::from(data.as_slice());
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &typed, Gl::DYNAMIC_DRAW);
            *size = (data.len() / 6) as i32;
            self.plane_center = Some(view.center[0]);
        }
        let uniforms = &self.uniforms;
        let minute = (Date::now() / 60_000.0).floor();
        if minute != self.minute {
            self.minute = minute;
            self.sun = geometry::sun(&Date::new_0());
        }
        gl.viewport(0, 0, width, height);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.uniform2f(uniforms.scale.as_ref(), view.scale[0], view.scale[1]);
        gl.uniform2f(uniforms.center.as_ref(), view.center[0], view.center[1]);
        gl.uniform1i(uniforms.flat.as_ref(), i32::from(view.flat));
        gl.uniform1i(uniforms.simple.as_ref(), i32::from(view.simple || view.flat));
        gl.uniform1i(uniforms.dark.as_ref(), i32::from(view.dark));
        gl.uniform3fv_with_f32_array(uniforms.sun.as_ref(), &self.sun);
        gl.uniform1f(uniforms.point_size.as_ref(), 9.0 * view.pixel_ratio);
        let worlds: &[f32] = if view.flat { &[-TAU, 0.0, TAU] } else { &[0.0] };
        for world in worlds {
            gl.uniform1f(uniforms.world.as_ref(), *world);
            self.draw_buffer(0, 0, Gl::TRIANGLES);
            self.draw_buffer(if view.flat { 2 } else { 1 }, 1, Gl::LINES);
            self.draw_buffer(3, 2, Gl::POINTS);
        }
    }

    fn draw_buffer(&self, index: usize, layer: i32, mode: u32) {
        let (buffer, size) = &self.buffers[index];
        let gl = &self.gl;
        gl.uniform1i(self.uniforms.layers.as_ref(), layer);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(buffer));
        for index in 0..2 {
            gl.enable_vertex_attrib_array(index);
            gl.vertex_attrib_pointer_with_i32(index, 3, Gl::FLOAT, false, 24, index as i32 * 12);
        }
        gl.draw_arrays(mode, 0, *size);
    }

    pub fn counts(&self) -> [usize; 3] {
        [self.textures.len(), self.buffers.len(), 1]
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.gl.use_program(None);
        self.gl.bind_buffer(Gl::ARRAY_BUFFER, None);
        for index in 0..2 {
            self.gl.disable_vertex_attrib_array(index);
        }
        for (unit, texture) in self.textures.iter().enumerate() {
            self.gl.active_texture(Gl::TEXTURE0 + unit as u32);
            self.gl.bind_texture(Gl::TEXTURE_2D, None);
            self.gl.delete_texture(Some(texture));
        }
        for (buffer, _) in &self.buffers {
            self.gl.delete_buffer(Some(buffer));
        }
        self.gl.delete_program(Some(&self.program));
    }
}
