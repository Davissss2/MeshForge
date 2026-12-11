// Clean-room 1D Cubic Bezier, CSS/Graph-Editor Easing Solver & Implicit Spring-Damper (0 external deps)

/// Evaluate a 1D cubic Bezier curve at parameter `t` with control values `(p0, p1, p2, p3)`.
#[inline]
pub fn eval_cubic_bezier_1d(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let u = 1.0 - t;
    let u2 = u * u;
    let t2 = t * t;
    u2 * u * p0 + 3.0 * u2 * t * p1 + 3.0 * u * t2 * p2 + t2 * t * p3
}

/// Evaluate CSS / Graph-Editor `cubic-bezier(x1, y1, x2, y2)` easing at normalized time `u in [0, 1]`.
/// Uses safeguarded Newton-Raphson with bisection fallback to invert `x(t) = u` accurately even at zero-slope endpoints.
pub fn eval_bezier_ease(u: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let cx1 = x1.clamp(0.0, 1.0);
    let cx2 = x2.clamp(0.0, 1.0);
    if (cx1 - y1).abs() < 1e-6 && (cx2 - y2).abs() < 1e-6 {
        return u;
    }

    // x(t) = ((ax * t + bx) * t + cx) * t, with x(0) = 0 and x(1) = 1
    let cx = 3.0 * cx1;
    let bx = 3.0 * (cx2 - cx1) - cx;
    let ax = 1.0 - cx - bx;

    let sample_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let sample_dx = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;

    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    let mut t = u;

    for _ in 0..8 {
        let err = sample_x(t) - u;
        if err.abs() < 1e-6 {
            return eval_cubic_bezier_1d(t, 0.0, y1, y2, 1.0);
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let dx = sample_dx(t);
        if dx.abs() > 1e-6 {
            let next = t - err / dx;
            if next > lo && next < hi {
                t = next;
                continue;
            }
        }
        t = 0.5 * (lo + hi);
    }

    // Bisection refinement fallback for extreme flat-slope handles
    for _ in 0..14 {
        let err = sample_x(t) - u;
        if err.abs() < 1e-6 || (hi - lo) < 1e-6 {
            break;
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }

    eval_cubic_bezier_1d(t, 0.0, y1, y2, 1.0)
}

/// Unconditionally stable implicit Euler 1D spring-damper step returning `(new_pos, new_vel)`.
#[inline]
#[allow(dead_code)]
pub fn step_spring_damper(
    pos: f32,
    vel: f32,
    target: f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
) -> (f32, f32) {
    let h = dt.max(0.0);
    if h <= 1e-8 {
        return (pos, vel);
    }
    let k = stiffness.max(0.0);
    let c = damping.max(0.0);
    let denom = 1.0 + h * c + h * h * k;
    let new_vel = (vel + h * k * (target - pos)) / denom;
    let new_pos = pos + h * new_vel;
    (new_pos, new_vel)
}
