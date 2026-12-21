fn main() -> Result<(), Box<dyn std::error::Error>> {
    let width = 256;
    let height = 256;

    let world = World{
        spheres: vec![
            Sphere{
                pos: Vec3::new(0.0, 0.0, -4.0),
                radius: 1.0,
            },
        ]
    };

    let output = generate(&world, width, height);

    save_rgba(output.as_slice(), 256, 256, "output/out.png")?;
    Ok(())
}

fn generate(world: &World, width: usize, height: usize) -> Vec<u8> {
    let aspect = width as f32 / height as f32;
    let first_dir = Vec3::new(-aspect * 0.5, -0.5, -1.0);

    let mut buf: Vec<u8> = vec![0; width * height * 4];
    for y_pixel in 0..width {
        let percent = 100.0 * y_pixel as f32 / height as f32;
        println!("Tracing row {y_pixel}/{height} ({percent}%)");

        let y = y_pixel as f32 / height as f32;
        for x_pixel in 0..height {
            let x = x_pixel as f32 / height as f32;

            let dir = first_dir + Vec3::new(x, y, 0.0);
            let ray = Ray{
                pos: Vec3::all(0.0),
                dir: dir.normalize(),
            };

            let sphere_hits = world.spheres.iter().flat_map(|sphere| sphere.raycast(ray));

            let nearest_hit = sphere_hits.min_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t));
            match nearest_hit {
                None => {
                    buf[y_pixel * width * 4 + x_pixel * 4 + 0] = 0;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 1] = 0;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 2] = 0;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 3] = 255;
                },
                Some(hit) => {
                    buf[y_pixel * width * 4 + x_pixel * 4 + 0] = (hit.pos.x * 255.0) as u8;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 1] = (hit.pos.y * 255.0) as u8;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 2] = (hit.pos.z * 255.0) as u8;
                    buf[y_pixel * width * 4 + x_pixel * 4 + 3] = 255;
                }
            }
        }
    }

    buf
}

struct World {
    spheres: Vec<Sphere>
}

#[derive(Clone, Copy)]
struct Sphere {
    pos: Vec3,
    radius: f32,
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
        let pos = ray.pos + ray.dir * t;
        let normal = (pos - self.pos) / self.radius;

        Some(RayHit{ t, pos, normal })
    }
}

#[derive(Clone, Copy)]
struct RayHit {
    t: f32,
    pos: Vec3,
    normal: Vec3,
}

#[derive(Clone, Copy)]
struct Ray {
    pos: Vec3,
    dir: Vec3,
}

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn new(x: f32, y: f32, z: f32) -> Self { Self{x, y, z} }
    fn all(value: f32) -> Self { Self{x: value, y: value, z: value} }

    fn normalize(self) -> Vec3 { self / Vec3::dot(self, self).sqrt() }

    fn dot(lhs: Vec3, rhs: Vec3) -> f32 { lhs.x * rhs.x + lhs.y * rhs.y + lhs.z * rhs.z }

    fn cross(lhs: Vec3, rhs: Vec3) -> Self {
        Vec3::new(
            lhs.y * rhs.z - lhs.z * rhs.y,
            lhs.z * rhs.x - lhs.x * rhs.z,
            lhs.x * rhs.y - lhs.y * rhs.x)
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

fn save_rgba(pixels: &[u8], width: u32, height: u32, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(pixels.len(), (width * height * 4) as usize);

    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(
            std::fs::File::create(path)?),
        width,
        height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(pixels)?;

    Ok(())
}
