fn main() -> Result<(), Box<dyn std::error::Error>> {
    let width = 1920 / 2;
    let height = 1080 / 2;
    let max_depth = 12;

    let world = World{
        dir_lights: vec![
            Light{
                dir: Vec3::new(-1.0, -1.0, -1.0).normalize(),
                color: Vec3::all(1.0),
            },
        ],
        point_lights: vec![
            PointLight{
                pos: Vec3::new(-2.0, 0.0, -2.0),
                color: Vec3::new(1.0, 0.0, 0.0) * 3.0,
            },
            PointLight{
                pos: Vec3::new(2.0, 0.0, -2.0),
                color: Vec3::new(0.0, 0.0, 1.0) * 3.0,
            },
        ],
        spheres: vec![
            Sphere{
                pos: Vec3::new(-1.0, 0.0, -4.0),
                radius: 0.9,
                color: Vec3::new(0.9, 0.4, 0.4)
            },
            Sphere{
                pos: Vec3::new(1.0, 0.0, -4.0),
                radius: 0.9,
                color: Vec3::new(0.4, 0.4, 0.9)
            },
            Sphere{
                pos: Vec3::new(0.0, -100.0, -4.0),
                radius: 99.0,
                color: Vec3::new(0.9, 0.9, 0.9)
            },
        ]
    };

    let output = generate(&world, max_depth, width, height);

    save_rgba(&output, width, height, "output/out.png")
}

fn generate(world: &World, max_depth: u32, width: usize, height: usize) -> Vec<Vec3> {
    let aspect = width as f32 / height as f32;
    let first_dir = Vec3::new(-aspect * 0.5, -0.5, -1.0);

    let mut pixels: Vec<Vec3> = vec![Vec3::all(0.0); width * height];
    for y_pixel in 0..height {
        let percent = 100.0 * y_pixel as f32 / height as f32;
        println!("Tracing row {y_pixel}/{height} ({percent}%)");

        let y = (height - y_pixel) as f32 / height as f32;
        for x_pixel in 0..width {
            let x = x_pixel as f32 / height as f32;
            pixels[y_pixel * width + x_pixel] = world.lightcast(Ray{
                pos: Vec3::all(0.0),
                dir: (first_dir + Vec3::new(x, y, 0.0)).normalize(), // does this need to be normalized?
            }, max_depth);
        }
    }
    println!("Tracing complete (100%)");
    pixels
}

struct World {
    dir_lights: Vec<Light>,
    point_lights: Vec<PointLight>,
    spheres: Vec<Sphere>,
}

impl World {
    fn raycast(&self, ray: Ray) -> Option<RayHit> {
        self.spheres.iter()
            .flat_map(|sphere| sphere.raycast(ray))
            .min_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t))
    }

    fn lightcast(&self, ray: Ray, max_depth: u32) -> Vec3 {
        if max_depth == 0 {
            return Vec3::all(0.0);
        }

        match self.raycast(ray) {
            None => Vec3::all(0.0),
            Some(hit) => {
                let dir_lights = self.dir_lights.iter()
                    .map(|light| hit.color * light.color * diffuse(hit.normal, -light.dir));

                let point_lights = self.point_lights.iter()
                    .map(|light| {
                        let diff = light.pos - hit.pos;
                        let dist2 = Vec3::dot(diff, diff);
                        let dist = dist2.sqrt();
                        hit.color * light.color * diffuse(hit.normal, diff / dist) / dist2
                    });

                let direct_light = dir_lights
                    .chain(point_lights)
                    .fold(Vec3::all(0.0), |lhs, rhs| lhs + rhs);

                let bounce_light = hit.color * self.lightcast(Ray{pos: hit.pos, dir: ray.dir.reflect(hit.normal)}, max_depth - 1);

                Vec3::lerp(direct_light, bounce_light, 0.5)
            }
        }
    }
}

fn diffuse(surface_normal: Vec3, light_dir: Vec3) -> f32 {
    Vec3::dot(surface_normal, light_dir).clamp(0.0, 1.0)
}

struct Light {
    dir: Vec3,
    color: Vec3,
}

struct PointLight {
    pos: Vec3,
    color: Vec3,
}

struct Sphere {
    pos: Vec3,
    radius: f32,
    color: Vec3,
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

        Some(RayHit{ t, pos, normal, color: self.color })
    }
}

struct RayHit {
    t: f32,
    pos: Vec3,
    normal: Vec3,
    color: Vec3,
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

    fn cross(lhs: Vec3, rhs: Vec3) -> Vec3 {
        Vec3::new(
            lhs.y * rhs.z - lhs.z * rhs.y,
            lhs.z * rhs.x - lhs.x * rhs.z,
            lhs.x * rhs.y - lhs.y * rhs.x)
    }

    fn reflect(self, normal: Vec3) -> Vec3 {
        self - normal * Vec3::dot(self, normal) * 2.0
    }

    fn lerp(lhs: Vec3, rhs: Vec3, t: f32) -> Vec3 {
        return lhs - (rhs + lhs) * t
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

fn save_rgba(colors: &[Vec3], width: usize, height: usize, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(colors.len(), width * height);

    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(
            std::fs::File::create(path)?),
        width as u32,
        height as u32);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let pixels: Vec<u8> = colors.iter()
        .flat_map(|c| [
            ((c.x.clamp(0.0, 1.0) * 255.999) as u8),
            ((c.y.clamp(0.0, 1.0) * 255.999) as u8),
            ((c.z.clamp(0.0, 1.0) * 255.999) as u8),
            255,
        ])
        .collect();

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&pixels)?;

    Ok(())
}
