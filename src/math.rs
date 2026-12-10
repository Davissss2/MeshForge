use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[allow(dead_code)]
impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const ONE: Self = Self { x: 1.0, y: 1.0, z: 1.0 };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn from_arr(a: [f32; 3]) -> Self {
        Self { x: a[0], y: a[1], z: a[2] }
    }

    pub fn to_arr(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }

    pub fn len_sq(self) -> f32 {
        self.dot(self)
    }

    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }

    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-8 { self / l } else { Self::new(0.0, 1.0, 0.0) }
    }

    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }

    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self { Self::new(self.x + o.x, self.y + o.y, self.z + o.z) }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self { Self::new(self.x - o.x, self.y - o.y, self.z - o.z) }
}
impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, s: f32) -> Self { Self::new(self.x * s, self.y * s, self.z * s) }
}
impl Div<f32> for Vec3 {
    type Output = Self;
    fn div(self, s: f32) -> Self { Self::new(self.x / s, self.y / s, self.z / s) }
}
impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) }
}

// Column-major 4x4 matrix (OpenGL / glTF convention)
#[derive(Clone, Copy, Debug)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Mat4 {
    pub fn identity() -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.m[k * 4 + row] * rhs.m[col * 4 + k];
                }
                out[col * 4 + row] = sum;
            }
        }
        Self { m: out }
    }

    pub fn from_trs(pos: [f32; 3], rot_deg: [f32; 3], scale: [f32; 3]) -> Self {
        let rx = rot_deg[0].to_radians();
        let ry = rot_deg[1].to_radians();
        let rz = rot_deg[2].to_radians();
        let (sx, cx) = rx.sin_cos();
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();

        // Intrinsic YXZ / XYZ standard Euler: Rz * Ry * Rx
        let m00 = cy * cz;
        let m01 = sx * sy * cz - cx * sz;
        let m02 = cx * sy * cz + sx * sz;

        let m10 = cy * sz;
        let m11 = sx * sy * sz + cx * cz;
        let m12 = cx * sy * sz - sx * cz;

        let m20 = -sy;
        let m21 = sx * cy;
        let m22 = cx * cy;

        Self {
            m: [
                m00 * scale[0], m10 * scale[0], m20 * scale[0], 0.0,
                m01 * scale[1], m11 * scale[1], m21 * scale[1], 0.0,
                m02 * scale[2], m12 * scale[2], m22 * scale[2], 0.0,
                pos[0],         pos[1],         pos[2],         1.0,
            ],
        }
    }

    pub fn transform_point(self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0] * p.x + self.m[4] * p.y + self.m[8] * p.z + self.m[12],
            self.m[1] * p.x + self.m[5] * p.y + self.m[9] * p.z + self.m[13],
            self.m[2] * p.x + self.m[6] * p.y + self.m[10] * p.z + self.m[14],
        )
    }

    pub fn transform_vec4(self, x: f32, y: f32, z: f32, w: f32) -> [f32; 4] {
        [
            self.m[0] * x + self.m[4] * y + self.m[8] * z + self.m[12] * w,
            self.m[1] * x + self.m[5] * y + self.m[9] * z + self.m[13] * w,
            self.m[2] * x + self.m[6] * y + self.m[10] * z + self.m[14] * w,
            self.m[3] * x + self.m[7] * y + self.m[11] * z + self.m[15] * w,
        ]
    }

    // Precompute 3x3 cofactor matrix (inverse transpose of upper 3x3) for batch normal transforms
    pub fn normal_matrix(self) -> [f32; 9] {
        let a00 = self.m[0]; let a01 = self.m[4]; let a02 = self.m[8];
        let a10 = self.m[1]; let a11 = self.m[5]; let a12 = self.m[9];
        let a20 = self.m[2]; let a21 = self.m[6]; let a22 = self.m[10];
        [
            a11 * a22 - a12 * a21, -(a10 * a22 - a12 * a20), a10 * a21 - a11 * a20,
            -(a01 * a22 - a02 * a21), a00 * a22 - a02 * a20, -(a00 * a21 - a01 * a20),
            a01 * a12 - a02 * a11, -(a00 * a12 - a02 * a10), a00 * a11 - a01 * a10,
        ]
    }

    #[inline]
    pub fn transform_normal_unnorm(nm: &[f32; 9], n: Vec3) -> Vec3 {
        Vec3::new(
            nm[0] * n.x + nm[1] * n.y + nm[2] * n.z,
            nm[3] * n.x + nm[4] * n.y + nm[5] * n.z,
            nm[6] * n.x + nm[7] * n.y + nm[8] * n.z,
        )
    }

    #[inline]
    pub fn transform_normal_with(nm: &[f32; 9], n: Vec3) -> Vec3 {
        Self::transform_normal_unnorm(nm, n).norm()
    }

    // Transform normal using cofactor (inverse transpose of upper 3x3)
    pub fn transform_normal(self, n: Vec3) -> Vec3 {
        let nm = self.normal_matrix();
        Self::transform_normal_with(&nm, n)
    }

    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let f = (target - eye).norm();
        let mut s = f.cross(up);
        if s.len_sq() < 1e-8 {
            s = f.cross(Vec3::new(1.0, 0.0, 0.0));
        }
        s = s.norm();
        let u = s.cross(f);
        Self {
            m: [
                s.x, u.x, -f.x, 0.0,
                s.y, u.y, -f.y, 0.0,
                s.z, u.z, -f.z, 0.0,
                -s.dot(eye), -u.dot(eye), f.dot(eye), 1.0,
            ],
        }
    }

    pub fn perspective(fov_deg: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_deg.to_radians() * 0.5).tan();
        let nf = 1.0 / (near - far);
        Self {
            m: [
                f / aspect, 0.0, 0.0, 0.0,
                0.0, f, 0.0, 0.0,
                0.0, 0.0, (far + near) * nf, -1.0,
                0.0, 0.0, 2.0 * far * near * nf, 0.0,
            ],
        }
    }

    pub fn from_translation(t: [f32; 3]) -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                t[0], t[1], t[2], 1.0,
            ],
        }
    }

    #[allow(dead_code)]
    pub fn inverse(self) -> Self {
        let m = self.m;
        let mut inv = [0.0f32; 16];
        inv[0] = m[5]*m[10]*m[15] - m[5]*m[11]*m[14] - m[9]*m[6]*m[15] + m[9]*m[7]*m[14] + m[13]*m[6]*m[11] - m[13]*m[7]*m[10];
        inv[4] = -m[4]*m[10]*m[15] + m[4]*m[11]*m[14] + m[8]*m[6]*m[15] - m[8]*m[7]*m[14] - m[12]*m[6]*m[11] + m[12]*m[7]*m[10];
        inv[8] = m[4]*m[9]*m[15] - m[4]*m[11]*m[13] - m[8]*m[5]*m[15] + m[8]*m[7]*m[13] + m[12]*m[5]*m[11] - m[12]*m[7]*m[9];
        inv[12] = -m[4]*m[9]*m[14] + m[4]*m[10]*m[13] + m[8]*m[5]*m[14] - m[8]*m[6]*m[13] - m[12]*m[5]*m[10] + m[12]*m[6]*m[9];
        inv[1] = -m[1]*m[10]*m[15] + m[1]*m[11]*m[14] + m[9]*m[2]*m[15] - m[9]*m[3]*m[14] - m[13]*m[2]*m[11] + m[13]*m[3]*m[10];
        inv[5] = m[0]*m[10]*m[15] - m[0]*m[11]*m[14] - m[8]*m[2]*m[15] + m[8]*m[3]*m[14] + m[12]*m[2]*m[11] - m[12]*m[3]*m[10];
        inv[9] = -m[0]*m[9]*m[15] + m[0]*m[11]*m[13] + m[8]*m[1]*m[15] - m[8]*m[3]*m[13] - m[12]*m[1]*m[11] + m[12]*m[3]*m[9];
        inv[13] = m[0]*m[9]*m[14] - m[0]*m[10]*m[13] - m[8]*m[1]*m[14] + m[8]*m[2]*m[13] + m[12]*m[1]*m[10] - m[12]*m[2]*m[9];
        inv[2] = m[1]*m[6]*m[15] - m[1]*m[7]*m[14] - m[5]*m[2]*m[15] + m[5]*m[3]*m[14] + m[13]*m[2]*m[7] - m[13]*m[3]*m[6];
        inv[6] = -m[0]*m[6]*m[15] + m[0]*m[7]*m[14] + m[4]*m[2]*m[15] - m[4]*m[3]*m[14] - m[12]*m[2]*m[7] + m[12]*m[3]*m[6];
        inv[10] = m[0]*m[5]*m[15] - m[0]*m[7]*m[13] - m[4]*m[1]*m[15] + m[4]*m[3]*m[13] + m[12]*m[1]*m[7] - m[12]*m[3]*m[5];
        inv[14] = -m[0]*m[5]*m[14] + m[0]*m[6]*m[13] + m[4]*m[1]*m[14] - m[4]*m[2]*m[13] - m[12]*m[1]*m[6] + m[12]*m[2]*m[5];
        inv[3] = -m[1]*m[6]*m[11] + m[1]*m[7]*m[10] + m[5]*m[2]*m[11] - m[5]*m[3]*m[10] - m[9]*m[2]*m[7] + m[9]*m[3]*m[6];
        inv[7] = m[0]*m[6]*m[11] - m[0]*m[7]*m[10] - m[4]*m[2]*m[11] + m[4]*m[3]*m[10] + m[8]*m[2]*m[7] - m[8]*m[3]*m[6];
        inv[11] = -m[0]*m[5]*m[11] + m[0]*m[7]*m[9] + m[4]*m[1]*m[11] - m[4]*m[3]*m[9] - m[8]*m[1]*m[7] + m[8]*m[3]*m[5];
        inv[15] = m[0]*m[5]*m[10] - m[0]*m[6]*m[9] - m[4]*m[1]*m[10] + m[4]*m[2]*m[9] + m[8]*m[1]*m[6] - m[8]*m[2]*m[5];
        let det = m[0]*inv[0] + m[1]*inv[4] + m[2]*inv[8] + m[3]*inv[12];
        if det.abs() < 1e-10 {
            return Self::identity();
        }
        let inv_det = 1.0 / det;
        for v in &mut inv { *v *= inv_det; }
        Self { m: inv }
    }
}

// Convert intrinsic Rz * Ry * Rx Euler degrees to unit quaternion [x, y, z, w] (glTF order)
pub fn euler_deg_to_quat(rot_deg: [f32; 3]) -> [f32; 4] {
    let (sx, cx) = (rot_deg[0].to_radians() * 0.5).sin_cos();
    let (sy, cy) = (rot_deg[1].to_radians() * 0.5).sin_cos();
    let (sz, cz) = (rot_deg[2].to_radians() * 0.5).sin_cos();
    let x = sx * cy * cz - cx * sy * sz;
    let y = cx * sy * cz + sx * cy * sz;
    let z = cx * cy * sz - sx * sy * cz;
    let w = cx * cy * cz + sx * sy * sz;
    let len = (x * x + y * y + z * z + w * w).sqrt().max(1e-8);
    [x / len, y / len, z / len, w / len]
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
