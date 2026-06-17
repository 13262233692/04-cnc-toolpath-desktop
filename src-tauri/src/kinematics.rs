use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MachineConfig {
    pub a_axis_center_x: f64,
    pub a_axis_center_y: f64,
    pub a_axis_center_z: f64,
    pub c_axis_center_x: f64,
    pub c_axis_center_y: f64,
    pub c_axis_center_z: f64,
    pub a_axis_min: f64,
    pub a_axis_max: f64,
    pub c_axis_min: f64,
    pub c_axis_max: f64,
    pub a_axis_home: f64,
    pub c_axis_home: f64,
    pub tool_length: f64,
    pub rotation_direction_a: i32,
    pub rotation_direction_c: i32,
    pub max_angular_step: f64,
    pub enable_rtcp: bool,
}

impl Default for MachineConfig {
    fn default() -> Self {
        MachineConfig {
            a_axis_center_x: 0.0,
            a_axis_center_y: 0.0,
            a_axis_center_z: 0.0,
            c_axis_center_x: 0.0,
            c_axis_center_y: 0.0,
            c_axis_center_z: 0.0,
            a_axis_min: -120.0,
            a_axis_max: 30.0,
            c_axis_min: -360.0,
            c_axis_max: 360.0,
            a_axis_home: 0.0,
            c_axis_home: 0.0,
            tool_length: 0.0,
            rotation_direction_a: 1,
            rotation_direction_c: 1,
            max_angular_step: 5.0,
            enable_rtcp: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub i: f64,
    pub j: f64,
    pub k: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FiveAxisPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub a: f64,
    pub c: f64,
    pub source_x: f64,
    pub source_y: f64,
    pub source_z: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InverseResult {
    pub points: Vec<FiveAxisPoint>,
    pub total_points: usize,
    pub error_count: usize,
    pub out_of_range_count: usize,
    pub max_a: f64,
    pub min_a: f64,
    pub max_c: f64,
    pub min_c: f64,
    pub warnings: Vec<String>,
}

fn deg_to_rad(d: f64) -> f64 { d * PI / 180.0 }
fn rad_to_deg(r: f64) -> f64 { r * 180.0 / PI }

fn normalize_angle(angle: f64) -> f64 {
    let mut a = angle % 360.0;
    if a > 180.0 { a -= 360.0; }
    if a < -180.0 { a += 360.0; }
    a
}

fn clamp_angle(value: f64, min: f64, max: f64) -> (f64, bool) {
    if value < min { (min, true) }
    else if value > max { (max, true) }
    else { (value, false) }
}

fn normalize_vector(i: f64, j: f64, k: f64) -> (f64, f64, f64) {
    let len = (i * i + j * j + k * k).sqrt();
    if len < 1e-12 {
        (0.0, 0.0, 1.0)
    } else {
        (i / len, j / len, k / len)
    }
}

fn rotate_c(x: f64, y: f64, c_rad: f64) -> (f64, f64) {
    let cos_c = c_rad.cos();
    let sin_c = c_rad.sin();
    (x * cos_c - y * sin_c, x * sin_c + y * cos_c)
}

fn rotate_a(y: f64, z: f64, a_rad: f64) -> (f64, f64) {
    let cos_a = a_rad.cos();
    let sin_a = a_rad.sin();
    (y * cos_a - z * sin_a, y * sin_a + z * cos_a)
}

fn inverse_rotate_c(x: f64, y: f64, c_rad: f64) -> (f64, f64) {
    let cos_c = (-c_rad).cos();
    let sin_c = (-c_rad).sin();
    (x * cos_c - y * sin_c, x * sin_c + y * cos_c)
}

fn inverse_rotate_a(y: f64, z: f64, a_rad: f64) -> (f64, f64) {
    let cos_a = (-a_rad).cos();
    let sin_a = (-a_rad).sin();
    (y * cos_a - z * sin_a, y * sin_a + z * cos_a)
}

pub fn solve_angles_from_normal(
    nx: f64, ny: f64, nz: f64,
    cfg: &MachineConfig,
) -> (f64, f64, bool) {
    let (nx, ny, nz) = normalize_vector(nx, ny, nz);

    if nz.abs() < 1e-6 && nx.abs() < 1e-6 && ny.abs() < 1e-6 {
        return (cfg.a_axis_home, cfg.c_axis_home, false);
    }

    let mut a_angle = if nz >= 1.0 {
        0.0
    } else if nz <= -1.0 {
        180.0
    } else {
        rad_to_deg(nz.acos())
    };

    a_angle *= cfg.rotation_direction_a as f64;
    let (a_clamped, a_oob) = clamp_angle(a_angle, cfg.a_axis_min, cfg.a_axis_max);

    let a_rad = deg_to_rad(a_clamped);
    let sin_a = a_rad.sin();

    let mut c_angle = if sin_a.abs() < 1e-6 {
        0.0
    } else {
        let proj_x = nx / sin_a;
        let proj_y = -ny / sin_a;
        let c = rad_to_deg(proj_y.atan2(proj_x));
        c * cfg.rotation_direction_c as f64
    };

    c_angle = normalize_angle(c_angle);
    let (c_clamped, c_oob) = clamp_angle(c_angle, cfg.c_axis_min, cfg.c_axis_max);

    (a_clamped, c_clamped, a_oob || c_oob)
}

pub fn inverse_kinematics_single(
    tp: &ToolPoint,
    cfg: &MachineConfig,
) -> (FiveAxisPoint, bool) {
    let (a_angle, c_angle, oob_angles) = solve_angles_from_normal(
        tp.i, tp.j, tp.k, cfg,
    );

    let a_rad = deg_to_rad(a_angle / cfg.rotation_direction_a as f64);
    let c_rad = deg_to_rad(c_angle / cfg.rotation_direction_c as f64);

    let (mut wx, mut wy, mut wz) = (tp.x, tp.y, tp.z);

    if cfg.enable_rtcp {
        let dx_c = wx - cfg.c_axis_center_x;
        let dy_c = wy - cfg.c_axis_center_y;
        let dz_c = wz - cfg.c_axis_center_z;

        let (x1, y1) = inverse_rotate_c(dx_c, dy_c, c_rad);
        let (x1, y1) = rotate_c(x1, y1, c_rad);

        let (x2, y2, z2) = (
            x1 + cfg.c_axis_center_x,
            y1 + cfg.c_axis_center_y,
            dz_c + cfg.c_axis_center_z,
        );

        let dx_a = x2 - cfg.a_axis_center_x;
        let dy_a = y2 - cfg.a_axis_center_y;
        let dz_a = z2 - cfg.a_axis_center_z;

        let (y3, z3) = inverse_rotate_a(dy_a, dz_a, a_rad);
        let (y3, z3) = rotate_a(y3, z3, a_rad);

        wx = dx_a + cfg.a_axis_center_x;
        wy = y3 + cfg.a_axis_center_y;
        wz = z3 + cfg.a_axis_center_z;
    } else {
        let pivot_cx = cfg.c_axis_center_x;
        let pivot_cy = cfg.c_axis_center_y;
        let pivot_cz = cfg.c_axis_center_z;
        let pivot_ax = cfg.a_axis_center_x;
        let pivot_ay = cfg.a_axis_center_y;
        let pivot_az = cfg.a_axis_center_z;

        let dx = wx - pivot_cx;
        let dy = wy - pivot_cy;
        let dz = wz - pivot_cz;

        let (rx1, ry1) = inverse_rotate_c(dx, dy, c_rad);

        let (rx2, ry2, rz2) = (
            rx1 + pivot_cx - pivot_ax,
            ry1 + pivot_cy - pivot_ay,
            dz + pivot_cz - pivot_az,
        );

        let (ry3, rz3) = inverse_rotate_a(ry2, rz2, a_rad);

        wx = rx2 + pivot_ax;
        wy = ry3 + pivot_ay;
        wz = rz3 + pivot_az;

        let dx_t = pivot_ax - pivot_cx;
        let dy_t = pivot_ay - pivot_cy;
        let dz_t = pivot_az - pivot_cz;

        let (rx_c, ry_c) = inverse_rotate_c(dx_t, dy_t, c_rad);
        let (_ry_a, _rz_a) = inverse_rotate_a(ry_c + rx_c - pivot_ax + pivot_cx, dz_t, a_rad);

        wx = wx - (rx_c + pivot_cx - pivot_ax);
        wy = wy - (ry_c + pivot_cy - pivot_ay);
        wz = wz - (dz_t + pivot_cz - pivot_az);
    }

    if cfg.tool_length.abs() > 1e-6 {
        let (nx, ny, nz) = normalize_vector(tp.i, tp.j, tp.k);
        wz -= cfg.tool_length * nz;
        wx -= cfg.tool_length * nx;
        wy -= cfg.tool_length * ny;
    }

    (FiveAxisPoint {
        x: round6(wx),
        y: round6(wy),
        z: round6(wz),
        a: round4(a_angle),
        c: round4(c_angle),
        source_x: tp.x,
        source_y: tp.y,
        source_z: tp.z,
    }, oob_angles)
}

fn round6(v: f64) -> f64 { (v * 1_000_000.0).round() / 1_000_000.0 }
fn round4(v: f64) -> f64 { (v * 10_000.0).round() / 10_000.0 }

pub fn solve_trajectory(
    tool_points: Vec<ToolPoint>,
    cfg: &MachineConfig,
) -> InverseResult {
    let mut points: Vec<FiveAxisPoint> = Vec::with_capacity(tool_points.len());
    let error_count = 0usize;
    let mut out_of_range_count = 0usize;
    let mut warnings: Vec<String> = Vec::new();

    let mut min_a = f64::MAX;
    let mut max_a = f64::MIN;
    let mut min_c = f64::MAX;
    let mut max_c = f64::MIN;

    let mut prev_a: Option<f64> = None;
    let mut prev_c: Option<f64> = None;

    for (idx, tp) in tool_points.iter().enumerate() {
        let (pt, oob) = inverse_kinematics_single(tp, cfg);

        if let Some(pa) = prev_a {
            let diff = (pt.a - pa).abs();
            if diff > cfg.max_angular_step && cfg.max_angular_step > 0.0 {
                warnings.push(format!(
                    "行 {}: A轴跃变 {:.2}° 超过阈值 {:.2}°",
                    idx + 1, diff, cfg.max_angular_step
                ));
            }
        }
        if let Some(pc) = prev_c {
            let diff = (pt.c - pc).abs();
            let diff2 = (diff - 360.0).abs();
            let actual_diff = diff.min(diff2);
            if actual_diff > cfg.max_angular_step && cfg.max_angular_step > 0.0 {
                warnings.push(format!(
                    "行 {}: C轴跃变 {:.2}° 超过阈值 {:.2}°",
                    idx + 1, actual_diff, cfg.max_angular_step
                ));
            }
        }

        if oob {
            out_of_range_count += 1;
        }

        if pt.a < min_a { min_a = pt.a; }
        if pt.a > max_a { max_a = pt.a; }
        if pt.c < min_c { min_c = pt.c; }
        if pt.c > max_c { max_c = pt.c; }

        prev_a = Some(pt.a);
        prev_c = Some(pt.c);
        points.push(pt);
    }

    if out_of_range_count > 0 {
        warnings.push(format!(
            "警告: {} 个点的旋转轴角度超出机床行程范围已被裁剪",
            out_of_range_count
        ));
    }

    if warnings.len() > 100 {
        warnings.truncate(100);
        warnings.push("... (其余警告省略)".to_string());
    }

    InverseResult {
        total_points: tool_points.len(),
        error_count,
        out_of_range_count,
        max_a: round4(max_a),
        min_a: round4(min_a),
        max_c: round4(max_c),
        min_c: round4(min_c),
        warnings,
        points,
    }
}
