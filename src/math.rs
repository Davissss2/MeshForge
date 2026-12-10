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
    quat_norm([x, y, z, w])
}

#[inline]
pub fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-8 {
        let inv = 1.0 / len;
        [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

#[inline]
pub fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

#[inline]
pub fn quat_rotate_vec3(q: [f32; 4], v: Vec3) -> Vec3 {
    let qv = Vec3::new(q[0], q[1], q[2]);
    let t = qv.cross(v) * 2.0;
    v + t * q[3] + qv.cross(t)
}

#[inline]
pub fn quat_slerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    let u = t.clamp(0.0, 1.0);
    if dot > 0.9995 {
        return quat_norm([
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
            a[3] + (b[3] - a[3]) * u,
        ]);
    }
    let theta0 = dot.clamp(-1.0, 1.0).acos();
    let sin0 = theta0.sin();
    let s0 = ((1.0 - u) * theta0).sin() / sin0;
    let s1 = (u * theta0).sin() / sin0;
    quat_norm([
        a[0] * s0 + b[0] * s1,
        a[1] * s0 + b[1] * s1,
        a[2] * s0 + b[2] * s1,
        a[3] * s0 + b[3] * s1,
    ])
}

/// Shortest-arc rotation quaternion taking unit vector `from` to unit vector `to`.
pub fn quat_from_two_vecs(from: Vec3, to: Vec3) -> [f32; 4] {
    let a = from.norm();
    let b = to.norm();
    let d = a.dot(b).clamp(-1.0, 1.0);
    if d > 0.9999 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    if d < -0.9999 {
        let ortho = if a.x.abs() < 0.8 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
        let axis = a.cross(ortho).norm();
        return [axis.x, axis.y, axis.z, 0.0];
    }
    let c = a.cross(b);
    quat_norm([c.x, c.y, c.z, 1.0 + d])
}

/// Axis-angle (radians) to unit quaternion.
pub fn quat_from_axis_angle(axis: Vec3, rad: f32) -> [f32; 4] {
    let a = axis.norm();
    let (s, c) = (rad * 0.5).sin_cos();
    quat_norm([a.x * s, a.y * s, a.z * s, c])
}

/// Convert unit quaternion [x, y, z, w] back to intrinsic Rz * Ry * Rx Euler degrees.
pub fn quat_to_euler_deg(q: [f32; 4]) -> [f32; 3] {
    let [x, y, z, w] = quat_norm(q);
    let m00 = 1.0 - 2.0 * (y * y + z * z);
    let m10 = 2.0 * (x * y + z * w);
    let m20 = 2.0 * (x * z - y * w);
    let m21 = 2.0 * (y * z + x * w);
    let m22 = 1.0 - 2.0 * (x * x + y * y);
    let sy = (-m20).clamp(-1.0, 1.0);
    let ry = sy.asin();
    let (rx, rz) = if sy.abs() < 0.9999 {
        (m21.atan2(m22), m10.atan2(m00))
    } else {
        let m01 = 2.0 * (x * y - z * w);
        let m11 = 1.0 - 2.0 * (x * x + z * z);
        ((-m01).atan2(m11), 0.0)
    };
    [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()]
}

/// Build column-major Mat4 from translation, unit quaternion [x,y,z,w], and scale.
pub fn mat4_from_tqs(pos: [f32; 3], q: [f32; 4], scale: [f32; 3]) -> Mat4 {
    let [x, y, z, w] = quat_norm(q);
    let xx = x * x; let yy = y * y; let zz = z * z;
    let xy = x * y; let xz = x * z; let yz = y * z;
    let wx = w * x; let wy = w * y; let wz = w * z;
    let m00 = 1.0 - 2.0 * (yy + zz);
    let m10 = 2.0 * (xy + wz);
    let m20 = 2.0 * (xz - wy);
    let m01 = 2.0 * (xy - wz);
    let m11 = 1.0 - 2.0 * (xx + zz);
    let m21 = 2.0 * (yz + wx);
    let m02 = 2.0 * (xz + wy);
    let m12 = 2.0 * (yz - wx);
    let m22 = 1.0 - 2.0 * (xx + yy);
    Mat4 {
        m: [
            m00 * scale[0], m10 * scale[0], m20 * scale[0], 0.0,
            m01 * scale[1], m11 * scale[1], m21 * scale[1], 0.0,
            m02 * scale[2], m12 * scale[2], m22 * scale[2], 0.0,
            pos[0],         pos[1],         pos[2],         1.0,
        ],
    }
}

/// Extract rigid rotation quaternion + translation from a column-major Mat4 (assumes positive scale).
pub fn mat4_to_quat_trans(mat: Mat4) -> ([f32; 4], [f32; 3]) {
    let c0 = Vec3::new(mat.m[0], mat.m[1], mat.m[2]).norm();
    let c1 = Vec3::new(mat.m[4], mat.m[5], mat.m[6]).norm();
    let c2 = Vec3::new(mat.m[8], mat.m[9], mat.m[10]).norm();
    let m00 = c0.x; let m01 = c1.x; let m02 = c2.x;
    let m10 = c0.y; let m11 = c1.y; let m12 = c2.y;
    let m20 = c0.z; let m21 = c1.z; let m22 = c2.z;
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    (quat_norm(q), [mat.m[12], mat.m[13], mat.m[14]])
}

/// Unit Dual Quaternion for volume-preserving Dual-Quaternion Skinning (DQS).
#[derive(Clone, Copy, Debug)]
pub struct DualQuat {
    pub real: [f32; 4], // unit rotation quat [x, y, z, w]
    pub dual: [f32; 4], // 0.5 * [tx, ty, tz, 0] * real
}

impl DualQuat {
    pub fn from_rigid_mat4(mat: Mat4) -> Self {
        let (r, t) = mat4_to_quat_trans(mat);
        let tq = [t[0], t[1], t[2], 0.0];
        let d = quat_mul(tq, r);
        Self {
            real: r,
            dual: [d[0] * 0.5, d[1] * 0.5, d[2] * 0.5, d[3] * 0.5],
        }
    }

    #[inline]
    pub fn transform_point_normal(&self, p: Vec3, n: Vec3) -> (Vec3, Vec3) {
        let r = self.real;
        let d = self.dual;
        let r_xyz = Vec3::new(r[0], r[1], r[2]);
        let d_xyz = Vec3::new(d[0], d[1], d[2]);
        let trans = (d_xyz * r[3] - r_xyz * d[3] + r_xyz.cross(d_xyz)) * 2.0;
        let rp = quat_rotate_vec3(r, p) + trans;
        let rn = quat_rotate_vec3(r, n).norm();
        (rp, rn)
    }
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
