use rayon::prelude::*;

fn main() {
    let width = 1920 / 8;
    let height = 1080 / 8;
    let pixel_samples = 512;
    let max_depth = 6;

    let world = World{
        spheres: vec![

            // sun
            Sphere{
                pos: Vec3::new(100000.0, 100000.0, 100000.0),
                radius: 50000.0,
                material: Material::light_source(Vec3::all(5.0)),
            },

            // ground
            Sphere{
                pos: Vec3::new(0.0, -100.0, -4.0),
                radius: 99.0,
                material: Material::rough(Vec3::all(0.7)),
            },

            // left
            Sphere{
                pos: Vec3::new(-1.0, 0.0, -4.0),
                radius: 0.9,
                material: Material::rough(Vec3::new(0.8, 0.3, 0.3)),
            },

            // right
            Sphere{
                pos: Vec3::new(1.0, 0.0, -4.0),
                radius: 0.9,
                material: Material::mirror(Vec3::all(1.0)),
            },

        ]
    };

    let output = world.render(
        Vec3::new(0.0, 0.0, 0.0),
        Mat3::identity(1.0),
        width,
        height,
        pixel_samples,
        max_depth);

    std::thread::scope(|thread_scope| {
        thread_scope.spawn(|| save_image(&output, width, height, "output/out.png").expect("Failed to write output to file"));

        let pixels: Vec<u32> = output
            .par_iter()
            .map(|c| linear_to_srgb(*c))
            .map(|c| (((c.x * 255.999) as u8 as u32) << 16)
                   | (((c.y * 255.999) as u8 as u32) << 8)
                   |  ((c.z * 255.999) as u8 as u32))
            .collect();

        let mut window = minifb::Window::new(
                "Path Tracer",
                1920, 1080,
                // 1280, 720,
                minifb::WindowOptions{
                    borderless: true,
                    title: false,
                    resize: false,
                    topmost: true,
                    ..minifb::WindowOptions::default()
                })
            .expect("Failed to open window");

        while window.is_open() && !window.is_key_down(minifb::Key::Q) {
            window.update_with_buffer(&pixels, width, height).expect("Failed to update window");
        }
    });
}

struct World {
    spheres: Vec<Sphere>,
}

impl World {

    fn render(&self, position: Vec3, rotation: Mat3, width: usize, height: usize, pixel_samples: u32, max_depth: u32) -> Vec<Vec3> {
        let aspect = width as f32 / height as f32;

        let rows = std::sync::atomic::AtomicUsize::new(0);
        let ret = (0..height)
            .into_par_iter()
            .rev()
            .flat_map_iter(|y_pixel| {
                let row = rows.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let percent = 100.0 * row as f32 / height as f32;
                println!("Tracing row {row}/{height} ({percent}%)");

                (0..width).map(move |x_pixel|
                    (0..pixel_samples).map(|sample| {
                        let idx = pixel_samples as usize * width * y_pixel
                            + pixel_samples as usize * x_pixel
                            + sample as usize;

                        let offset_x = random_f32(idx as u32);
                        let offset_y = random_f32((idx as u32).wrapping_add(123456789).wrapping_mul(123456789));

                        let ray = Ray{
                            pos: position,
                            dir: rotation * Vec3::new(
                                (x_pixel as f32 + offset_x) / height as f32 - aspect * 0.5,
                                (y_pixel as f32 + offset_y) / height as f32 - 0.5,
                                -1.0),
                        };
                        self.pathtrace(ray, max_depth)
                    })
                    .fold(Vec3::all(0.0), |l, r| l + r)
                    / pixel_samples as f32)
            })
            .map(aces_tonemap)
            .map(|c| c * 1.8)
            .collect();

        println!("Tracing complete (100%)");
        ret
    }

    fn pathtrace(&self, ray: Ray, max_depth: u32) -> Vec3 {
        if max_depth == 0 {
            return Vec3::all(0.0);
        }

        match self.raycast(ray) {
            None => Vec3::all(0.0),
            Some(hit) => {
                let next_max_depth = max_depth - 1;

                let emission = hit.material.emissive;

                let seed = (hit.pos.x.to_bits())
                         ^ (hit.pos.y.to_bits().rotate_left(11))
                         ^ (hit.pos.z.to_bits().rotate_left(22));

                let diffuse = match hit.material.roughness > 0.0 {
                    false => Vec3::all(0.0),
                    true => hit.material.color * self.pathtrace(
                        Ray{
                            pos: hit.pos,
                            dir: hit.normal + random_vec(seed),
                        },
                        next_max_depth)
                };

                let reflection = match hit.material.roughness < 1.0 {
                    false => Vec3::all(0.0),
                    true => hit.material.color * self.pathtrace(
                        Ray{
                            pos: hit.pos,
                            dir: ray.dir.reflect(hit.normal)
                        },
                        next_max_depth)
                };

                emission + Vec3::lerp(reflection, diffuse, hit.material.roughness)
            }
        }
    }

    fn raycast(&self, ray: Ray) -> Option<RayHit> {
        self.spheres.iter()
            .flat_map(|sphere| sphere.raycast(ray))
            .min_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t))
    }

}

struct Sphere {
    pos: Vec3,
    radius: f32,
    material: Material,
}

impl Sphere {
    fn raycast(&self, ray: Ray) -> Option<RayHit> {
        /*
         * (x - pos.x)^2 + ... = r^2
         * p = ray.pos + t * ray.dir
         * (x, y, z) = (ray.pos.x + t * ray.dir.x, ...)
         * (ray.pos.x + t * ray.dir.x - pos.x)^2 + ... = r^2
         * diff = ray.pos - pos
         * (diff.x + (t * ray.dir.x))^2 + ... = r^2
         * (diff.x^2 + 2*diff.x*(t * ray.dir.x) + (t * ray.dir.x)^2) + ... = r^2
         * (ray.dir.x^2*t^2 + 2*ray.dir.x*diff.x*t + diff.x^2) + ... = r^2
         * (ray.dir.x^2 + ...)*t^2 + 2*(ray.dir.x * diff.x + ...)*t + (diff.x^2 + ...) - r^2 = 0
         * dot(ray.dir, ray.dir)*t^2 + 2*dot(ray.dir, diff)*t + dot(diff, diff) - r^2 = 0
         * a = dot(ray.dir, ray.dir)
         * b = 2*dot(ray.dir, diff)
         * c = dot(diff, diff) - r^2
         * t = (-b +- sqrt(b^2 - 4*a*c)) / (2*a)
         * b = -2*h
         * h = -b / 2
         * h = -2*dot(ray.dir, diff) / 2
         * h = -dot(ray.dir, diff)
         * t = (--2*h +- sqrt((-2 * h)^2 - 4*a*c)) / (2*a)
         * t = (2*h +- sqrt(4*h^2 - 4*a*c)) / (2*a)
         * t = (2*h +- 2*sqrt(h^2 - a*c)) / (2*a)
         * t = (h +- sqrt(h^2 - a*c)) / (a)
         */

        let diff = ray.pos - self.pos;
        let a = Vec3::dot(ray.dir, ray.dir);
        let h = -Vec3::dot(ray.dir, diff);
        let c = Vec3::dot(diff, diff) - self.radius * self.radius;

        match h * h - a * c {
            disc if disc >= 0.0 => match (h - disc.sqrt()) / a {
                t if t > 0.001 => {
                    let pos = ray.pos + ray.dir * t;
                    Some(RayHit{
                        t,
                        pos,
                        normal: (pos - self.pos) / self.radius,
                        material: self.material.clone()
                    })
                },
                _ => match (h + disc.sqrt()) / a {
                    t if t > 0.001 => {
                        let pos = ray.pos + ray.dir * t;
                        Some(RayHit{
                            t,
                            pos,
                            normal: -(pos - self.pos) / self.radius,
                            material: self.material.clone()
                        })
                    },
                    _ => None,
                },
            },
            _ => None,
        }
    }
}

struct RayHit {
    t: f32,
    pos: Vec3,
    normal: Vec3,
    material: Material,
}

#[derive(Clone, Copy)]
struct Ray {
    pos: Vec3,
    dir: Vec3,
}

#[derive(Clone)]
struct Material {
    emissive: Vec3,
    color: Vec3,
    roughness: f32,
}

impl Material {
    fn mirror(tint: Vec3) -> Material {
        Material{
            emissive: Vec3::all(0.0),
            color: tint,
            roughness: 0.0,
        }
    }

    fn rough(color: Vec3) -> Material {
        Material{
            emissive: Vec3::all(0.0),
            color,
            roughness: 1.0,
        }
    }

    fn light_source(color:Vec3) -> Material {
        Material{
            emissive: color,
            color: Vec3::all(0.0),
            roughness: 1.0,
        }
    }
}

// https://github.com/TheRealMJP/BakingLab/blob/master/BakingLab/ACES.hlsl
fn aces_tonemap(color: Vec3) -> Vec3 {
    // sRGB => XYZ => D65_2_D60 => AP1 => RRT_SAT
    let aces_input: Mat3 = Mat3::new(
        Vec3::new(0.59719, 0.07600, 0.02840),
        Vec3::new(0.35458, 0.90834, 0.13383),
        Vec3::new(0.04823, 0.01566, 0.83777),
    );
    let color = aces_input * color;

    // Apply RRT and ODT
    let color = (color * (color + Vec3::all(0.0245786)) - Vec3::all(0.000090537))
              / (color * (color * Vec3::all(0.983729) + Vec3::all(0.432951)) + Vec3::all(0.238081));

    // ODT_SAT => XYZ => D60_2_D65 => sRGB
    let aces_output: Mat3 = Mat3::new(
        Vec3::new( 1.60475, -0.10208, -0.00327),
        Vec3::new(-0.53108,  1.10813, -0.07276),
        Vec3::new(-0.07367, -0.00605,  1.07602),
    );
    let color = aces_output * color;

    color.clamp(0.0, 1.0)
}

// https://github.com/TheRealMJP/BakingLab/blob/master/BakingLab/ToneMapping.hlsl
fn linear_to_srgb(color: Vec3) -> Vec3 {
    let map = |x: f32| { 1.055 * x.clamp(0.0, 1.0).powf(1.0 / 2.4) - 0.055 };
    Vec3::new(
        if color.x < 0.0031308 { color.x * 12.92 } else { map(color.x) },
        if color.y < 0.0031308 { color.y * 12.92 } else { map(color.y) },
        if color.z < 0.0031308 { color.z * 12.92 } else { map(color.z) })
}

// pcg
fn random_u32(input: u32) -> u32 {
    let state = input.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28).wrapping_add(4))) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}

fn random_f32(input: u32) -> f32 {
    (random_u32(input) >> 8) as f32 / (1 << 24) as f32
}

fn random_vec(input: u32) -> Vec3 {
    let t = 2.0 * std::f32::consts::PI * random_f32(input);
    let z = 2.0 * random_f32(input.wrapping_add(744165167)) - 1.0;
    let r = (1.0 - z * z).sqrt();
    Vec3::new(r * t.cos(), r * t.sin(), z)
}

#[derive(Clone, Copy, Debug)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3{x, y, z}
    }

    fn all(value: f32) -> Vec3 {
        Vec3{x: value, y: value, z: value}
    }

    fn length(self) -> f32 {
        Vec3::dot(self, self).sqrt()
    }

    fn normalize(self) -> Vec3 {
        self / self.length()
    }

    fn dot(lhs: Vec3, rhs: Vec3) -> f32 {
        lhs.x * rhs.x + lhs.y * rhs.y + lhs.z * rhs.z
    }

    fn cross(lhs: Vec3, rhs: Vec3) -> Vec3 {
        Vec3::new(
            lhs.y * rhs.z - lhs.z * rhs.y,
            lhs.z * rhs.x - lhs.x * rhs.z,
            lhs.x * rhs.y - lhs.y * rhs.x)
    }

    fn reflect(self, normal: Vec3) -> Vec3 {
        self - normal * Vec3::dot(self, normal) * 2.0
    }

    fn pow(self, exp: f32) -> Vec3 {
        Vec3::new(self.x.powf(exp), self.y.powf(exp), self.z.powf(exp))
    }

    fn lerp(lhs: Vec3, rhs: Vec3, t: f32) -> Vec3 {
        lhs + (rhs - lhs) * t
    }

    fn clamp(self, min: f32, max: f32) -> Vec3 {
        Vec3::new(self.x.clamp(min, max), self.y.clamp(min, max), self.z.clamp(min, max))
    }
}

impl std::ops::Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self::Output {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }
}

impl std::ops::AddAssign for Vec3 {
    fn add_assign(&mut self, other: Self) {
        self.x += other.x;
        self.y += other.y;
        self.z += other.z;
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self::Output {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

impl std::ops::SubAssign for Vec3 {
    fn sub_assign(&mut self, other: Self) {
        self.x -= other.x;
        self.y -= other.y;
        self.z -= other.z;
    }
}

impl std::ops::Mul for Vec3 {
    type Output = Self;

    fn mul(self, other: Self) -> Self::Output {
        Self {
            x: self.x * other.x,
            y: self.y * other.y,
            z: self.z * other.z,
        }
    }
}

impl std::ops::MulAssign for Vec3 {
    fn mul_assign(&mut self, other: Self) {
        self.x *= other.x;
        self.y *= other.y;
        self.z *= other.z;
    }
}

impl std::ops::Mul<f32> for Vec3 {
    type Output = Self;

    fn mul(self, other: f32) -> Self::Output {
        Self {
            x: self.x * other,
            y: self.y * other,
            z: self.z * other,
        }
    }
}

impl std::ops::MulAssign<f32> for Vec3 {
    fn mul_assign(&mut self, other: f32) {
        self.x *= other;
        self.y *= other;
        self.z *= other;
    }
}

impl std::ops::Div for Vec3 {
    type Output = Self;

    fn div(self, other: Self) -> Self::Output {
        Self {
            x: self.x / other.x,
            y: self.y / other.y,
            z: self.z / other.z,
        }
    }
}

impl std::ops::DivAssign for Vec3 {
    fn div_assign(&mut self, other: Self) {
        self.x /= other.x;
        self.y /= other.y;
        self.z /= other.z;
    }
}

impl std::ops::Div<f32> for Vec3 {
    type Output = Self;

    fn div(self, other: f32) -> Self::Output {
        Self {
            x: self.x / other,
            y: self.y / other,
            z: self.z / other,
        }
    }
}

impl std::ops::DivAssign<f32> for Vec3 {
    fn div_assign(&mut self, other: f32) {
        self.x /= other;
        self.y /= other;
        self.z /= other;
    }
}

impl std::ops::Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
}

// Column-major: x, y, z are the columns (basis vectors).
#[derive(Clone, Copy, Debug)]
struct Mat3 {
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Mat3 {
    fn new(x: Vec3, y: Vec3, z: Vec3) -> Mat3 {
        Mat3{x, y, z}
    }

    fn identity(s: f32) -> Mat3 {
        Mat3{
            x: Vec3::new(s, 0.0, 0.0),
            y: Vec3::new(0.0, s, 0.0),
            z: Vec3::new(0.0, 0.0, s),
        }
    }
}

impl std::ops::Add for Mat3 {
    type Output = Self;

    fn add(self, other: Self) -> Self::Output {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }
}

impl std::ops::AddAssign for Mat3 {
    fn add_assign(&mut self, other: Self) {
        self.x += other.x;
        self.y += other.y;
        self.z += other.z;
    }
}

impl std::ops::Sub for Mat3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self::Output {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

impl std::ops::SubAssign for Mat3 {
    fn sub_assign(&mut self, other: Self) {
        self.x -= other.x;
        self.y -= other.y;
        self.z -= other.z;
    }
}

impl std::ops::Mul<Vec3> for Mat3 {
    type Output = Vec3;

    fn mul(self, other: Vec3) -> Self::Output {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
}

impl std::ops::Mul for Mat3 {
    type Output = Self;

    fn mul(self, other: Self) -> Self::Output {
        Self {
            x: self * other.x,
            y: self * other.y,
            z: self * other.z,
        }
    }
}

impl std::ops::Mul<f32> for Mat3 {
    type Output = Self;

    fn mul(self, other: f32) -> Self::Output {
        Self {
            x: self.x * other,
            y: self.y * other,
            z: self.z * other,
        }
    }
}

impl std::ops::MulAssign<f32> for Mat3 {
    fn mul_assign(&mut self, other: f32) {
        self.x *= other;
        self.y *= other;
        self.z *= other;
    }
}

impl std::ops::Div<f32> for Mat3 {
    type Output = Self;

    fn div(self, other: f32) -> Self::Output {
        Self {
            x: self.x / other,
            y: self.y / other,
            z: self.z / other,
        }
    }
}

impl std::ops::DivAssign<f32> for Mat3 {
    fn div_assign(&mut self, other: f32) {
        self.x /= other;
        self.y /= other;
        self.z /= other;
    }
}

impl std::ops::Neg for Mat3 {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
}

fn save_image(colors: &[Vec3], width: usize, height: usize, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(colors.len(), width * height);

    let pixels: Vec<u8> = colors
        .par_iter()
        .map(|c| linear_to_srgb(*c))
        .flat_map(|c| [
            ((c.x * 255.999) as u8),
            ((c.y * 255.999) as u8),
            ((c.z * 255.999) as u8),
            255,
        ])
        .collect();

    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(
            std::fs::File::create(path)?),
        width as u32,
        height as u32);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&pixels)?;

    Ok(())
}
