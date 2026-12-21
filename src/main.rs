fn main() -> Result<(), Box<dyn std::error::Error>> {
    let width = 256;
    let height = 256;

    let world = World{
        dir_lights: vec![
            Light{
                dir: Vec3::new(-1.0, -1.0, -1.0).normalize(),
                color: Vec3::all(1.0),
            },
        ],
        point_lights: vec![],
        spheres: vec![
            Sphere{
                pos: Vec3::new(0.0, 0.0, -4.0),
                radius: 1.0,
                color: Vec3::all(1.0)
            },
        ]
    };

    let output = generate(&world, width, height);

    save_rgba(&output, 256, 256, "output/out.png")?;
    Ok(())
}

fn generate(world: &World, width: usize, height: usize) -> Vec<Vec3> {
    let aspect = width as f32 / height as f32;
    let first_dir = Vec3::new(-aspect * 0.5, -0.5, -1.0);

    let mut pixels: Vec<Vec3> = vec![Vec3::all(0.0); width * height];
    for y_pixel in 0..width {
        let percent = 100.0 * y_pixel as f32 / height as f32;
        println!("Tracing row {y_pixel}/{height} ({percent}%)");

        let y = (height - y_pixel) as f32 / height as f32;
        for x_pixel in 0..height {
            let x = x_pixel as f32 / height as f32;

            let dir = first_dir + Vec3::new(x, y, 0.0);
            let ray = Ray{
                pos: Vec3::all(0.0),
                dir: dir.normalize(), // does this need to be normalized?
            };

            let sphere_hits = world.spheres.iter().flat_map(|sphere| sphere.raycast(ray));

            let nearest_hit = sphere_hits.min_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t));
            match nearest_hit {
                None => {
                    pixels[y_pixel * width + x_pixel] = Vec3::all(0.0);
                },
                Some(hit) => {

                    let ambient_light = Vec3::all(0.1);

                    let dir_light = world.dir_lights.iter()
                        .map(|light| diffuse(&hit, &light))
                        .fold(Vec3::all(0.0), |lhs, rhs| lhs + rhs);

                    let point_light = world.point_lights.iter()
                        .map(|point_light| Light{dir: point_light.dir, color: point_light.color / point_light.pos.length()})
                        .map(|light| diffuse(&hit, &light))
                        .fold(Vec3::all(0.0), |lhs, rhs| lhs + rhs);

                    let light = ambient_light + dir_light + point_light;

                    pixels[y_pixel * width + x_pixel] = light;
                }
            }
        }
    }
    println!("Tracing complete (100%)");

    pixels
}

fn diffuse(hit: &RayHit, light: &Light) -> Vec3 {
    hit.color * light.color * Vec3::dot(hit.normal, -light.dir).clamp(0.0, 1.0)
}

struct World {
    dir_lights: Vec<Light>,
    point_lights: Vec<PointLight>,
    spheres: Vec<Sphere>,
}

struct Light {
    dir: Vec3,
    color: Vec3,
}

struct PointLight {
    pos: Vec3,
    dir: Vec3,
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
    fn new(x: f32, y: f32, z: f32) -> Self { Self{x, y, z} }
    fn all(value: f32) -> Self { Self{x: value, y: value, z: value} }

    fn length(self) -> f32 { Vec3::dot(self, self).sqrt() }

    fn normalize(self) -> Vec3 { self / self.length() }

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

fn save_rgba(colors: &[Vec3], width: u32, height: u32, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(colors.len(), (width * height) as usize);

    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(
            std::fs::File::create(path)?),
        width,
        height);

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
