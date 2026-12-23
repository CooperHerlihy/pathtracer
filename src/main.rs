use rayon::prelude::*;

fn main() {
    let max_depth = 8;
    let diffuse_samples = 4;
    let pixel_samples = 64;
    let width = 1920 / 2;
    let height = 1080 / 2;

    let world = World{
        spheres: vec![
            // sun
            Sphere{
                pos: Vec3::new(0.0, 10000.0, 0.0),
                radius: 9000.0,
                material: Material{
                    emissive: Vec3::all(10.0),
                    color: Vec3::new(0.0, 0.0, 0.0),
                    roughness: 0.5,
                },
            },
            // ground
            Sphere{
                pos: Vec3::new(0.0, -100.0, -4.0),
                radius: 99.0,
                material: Material{
                    emissive: Vec3::all(0.0),
                    color: Vec3::all(0.7),
                    roughness: 1.0,
                },
            },
            // left
            Sphere{
                pos: Vec3::new(-1.0, 0.0, -4.0),
                radius: 0.9,
                material: Material{
                    emissive: Vec3::all(0.0),
                    // emissive: Vec3::new(0.9, 0.4, 0.4),
                    color: Vec3::new(0.9, 0.4, 0.4),
                    // color: Vec3::all(1.0),
                    roughness: 0.0,
                },
            },
            // right
            Sphere{
                pos: Vec3::new(1.0, 0.0, -4.0),
                radius: 0.9,
                material: Material{
                    emissive: Vec3::all(0.0),
                    color: Vec3::new(0.4, 0.4, 0.9),
                    // color: Vec3::all(1.0),
                    roughness: 0.0,
                },
            },
        ]
    };

    let output = render(&world, max_depth, diffuse_samples, pixel_samples, width, height);

    std::thread::scope(|thread_scope| {
        thread_scope.spawn(|| save_image(&output, width, height, "output/out.png").expect("Failed to write output to file"));

        let pixels: Vec<u32> = output
            .par_iter()
            .map(|c| (((c.x * 255.999) as u8 as u32) << 16)
                   | (((c.y * 255.999) as u8 as u32) << 8)
                   |  ((c.z * 255.999) as u8 as u32))
            .collect();

        let mut window = minifb::Window::new(
                "Path Tracer",
                1920,
                1080,
                minifb::WindowOptions::default())
            .expect("Failed to open window");

        while window.is_open() && !window.is_key_down(minifb::Key::Q) {
            window.update_with_buffer(&pixels, width, height).expect("Failed to update window");
        }
    });
}

fn render(
    world: &World,
    max_depth: u32,
    diffuse_samples: u32,
    pixel_samples: u32,
    width: usize,
    height: usize
) -> Vec<Vec3> {
    let aspect = width as f32 / height as f32;
    let first_ray = Vec3::new(-aspect * 0.5, -0.5, -1.0);

    let rows = std::sync::atomic::AtomicUsize::new(0);
    (0..height)
        .into_par_iter()
        .rev()
        .flat_map_iter(|y_pixel| {
            let row = rows.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let percent = 100.0 * row as f32 / height as f32;
            println!("Tracing row {row}/{height} ({percent}%)");

            (0..width)
                .map(move |x_pixel| {
                    (0..pixel_samples)
                    .map(|sample_idx| {
                        let idx = pixel_samples as usize * width * y_pixel
                                + pixel_samples as usize * x_pixel
                                + sample_idx as usize;

                        let offset_x = random_f32(idx as u32) - 0.5;
                        let offset_y = random_f32((idx as u32).wrapping_mul(123456789)) - 0.5;

                        let ray = Ray{
                            pos: Vec3::all(0.0),
                            dir: first_ray + Vec3::new(
                                (x_pixel as f32 + offset_x) / height as f32,
                                (y_pixel as f32 + offset_y) / height as f32,
                                0.0),
                        };

                        world.pathtrace(ray, diffuse_samples, max_depth)
                    })
                    .fold(Vec3::all(0.0), |l, r| l + r)
                    / pixel_samples as f32
                })
        })
        .collect()
}

struct World {
    spheres: Vec<Sphere>,
}

impl World {
    fn raycast(&self, ray: Ray) -> Option<RayHit> {
        self.spheres.iter()
            .flat_map(|sphere| sphere.raycast(ray))
            .min_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t))
    }

    fn pathtrace(&self, ray: Ray, diffuse_samples: u32, max_depth: u32) -> Vec3 {
        if max_depth == 0 {
            return Vec3::all(0.0);
        }

        match self.raycast(ray) {
            // None => Vec3::new(0.4, 0.5, 0.7),
            // None => Vec3::all(1.0),
            // None => Vec3::all(0.1),
            None => Vec3::all(0.0),
            Some(hit) => {
                let next_diffuse_samples = (diffuse_samples / 2).max(1);
                let next_max_depth = max_depth - 1;

                let emission = hit.material.emissive * Vec3::dot(hit.normal, (ray.pos - hit.pos).normalize()).clamp(0.0, 1.0);

                let reflection = if hit.material.roughness < 1.0 {
                    hit.material.color * self.pathtrace(
                    Ray{pos: hit.pos, dir: ray.dir.reflect(hit.normal)},
                    next_diffuse_samples,
                    next_max_depth)
                } else {
                    Vec3::all(0.0)
                };

                let seed = hit.pos.x.to_bits() ^ (hit.pos.y.to_bits().rotate_left(11)) ^ (hit.pos.z.to_bits().rotate_left(22));
                let diffuse = if hit.material.roughness > 0.0 {
                    hit.material.color * (0..diffuse_samples)
                        .map(|i| self.pathtrace(
                            Ray{pos: hit.pos, dir: random_hemi(seed.wrapping_mul(123456789u32.wrapping_pow(i)), hit.normal)},
                            next_diffuse_samples,
                            next_max_depth))
                        .fold(Vec3::all(0.0), |lhs, rhs| lhs + rhs)
                        / diffuse_samples as f32
                } else {
                    Vec3::all(0.0)
                };

                (emission + Vec3::lerp(reflection, diffuse, hit.material.roughness))
                    * Vec3::dot(hit.normal, (ray.pos - hit.pos).normalize()).clamp(0.0, 1.0)
            }
        }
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
         * dot(ray.dir, ray.dir)*t^2 + 2*dot(ray.dir, diff.x)*t + dot(diff, diff) - r^2 = 0
         * a = dot(ray.dir, ray.dir)
         * b = 2*dot(ray.dir, diff.x)
         * c = dot(diff, diff) - r^2
         * t = (-b +- sqrt(b^2 - 4*a*c)) / (2*a)
         */

        let diff = ray.pos - self.pos;
        let a = Vec3::dot(ray.dir, ray.dir);
        let b = 2.0 * Vec3::dot(ray.dir, diff);
        let c = Vec3::dot(diff, diff) - self.radius * self.radius;

        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }

        let t = (-b - disc.sqrt()) / (2.0 * a);
        if t < 0.0 {
            return None;
        }

        let pos = ray.pos + ray.dir * t;
        let normal = (pos - self.pos) / self.radius;

        Some(RayHit{ t, pos, normal, material: self.material.clone() })
    }
}

struct RayHit {
    t: f32,
    pos: Vec3,
    normal: Vec3,
    material: Material,
}

#[derive(Clone)]
struct Material {
    emissive: Vec3,
    color: Vec3,
    roughness: f32,
}

#[derive(Clone, Copy)]
struct Ray {
    pos: Vec3,
    dir: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn new(x: f32, y: f32, z: f32) -> Vec3 { Vec3{x, y, z} }
    fn all(value: f32) -> Vec3 { Vec3{x: value, y: value, z: value} }

    fn length(self) -> f32 { Vec3::dot(self, self).sqrt() }

    fn normalize(self) -> Vec3 { self / self.length() }

    fn dot(lhs: Vec3, rhs: Vec3) -> f32 { lhs.x * rhs.x + lhs.y * rhs.y + lhs.z * rhs.z }

    // fn cross(lhs: Vec3, rhs: Vec3) -> Vec3 {
    //     Vec3::new(
    //         lhs.y * rhs.z - lhs.z * rhs.y,
    //         lhs.z * rhs.x - lhs.x * rhs.z,
    //         lhs.x * rhs.y - lhs.y * rhs.x)
    // }

    fn reflect(self, normal: Vec3) -> Vec3 {
        self - normal * Vec3::dot(self, normal) * 2.0
    }

    fn lerp(lhs: Vec3, rhs: Vec3, t: f32) -> Vec3 {
        lhs + (rhs - lhs) * t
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

// pcg
fn random_u32(input: u32) -> u32 {
    let state = input.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28).wrapping_add(4))) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}

fn random_f32(input: u32) -> f32 {
    random_u32(input) as f32 / u32::MAX as f32
}

fn random_vec(input: u32) -> Vec3 {
    let t = 2.0 * std::f32::consts::PI * random_f32(input);
    let z = 2.0 * random_f32(input.wrapping_add(744165167)) - 1.0;
    let r = (1.0 - z * z).sqrt();
    Vec3::new(r * t.cos(), r * t.sin(), z)
}

fn random_hemi(input: u32, dir: Vec3) -> Vec3 {
    let v = random_vec(input);
    if Vec3::dot(v, dir) >= 0.0 { v } else { -v }
}

fn save_image(colors: &[Vec3], width: usize, height: usize, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(colors.len(), width * height);

    let pixels: Vec<u8> = colors
        .par_iter()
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
