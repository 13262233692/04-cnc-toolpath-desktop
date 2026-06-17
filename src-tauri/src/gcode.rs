use serde::{Deserialize, Serialize};
use std::fs;
use tauri::command;
use crate::kinematics::{
    FiveAxisPoint, InverseResult, MachineConfig, ToolPoint, solve_trajectory,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolpathPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub line_index: usize,
    pub is_rapid: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GCodeLine {
    pub index: usize,
    pub raw: String,
    pub cleaned: String,
    pub command: Option<String>,
    pub params: Vec<(char, f64)>,
    pub is_comment: bool,
    pub is_empty: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParseResult {
    pub lines: Vec<GCodeLine>,
    pub toolpath: Vec<ToolpathPoint>,
    pub bounds: ToolpathBounds,
    pub total_lines: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolpathBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub min_z: f64,
    pub max_z: f64,
    pub width: f64,
    pub height: f64,
}

#[command]
pub fn parse_gcode_file(path: String) -> Result<ParseResult, String> {
    let content = fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {}", e))?;
    parse_gcode_content(content)
}

pub fn parse_gcode_content(content: String) -> Result<ParseResult, String> {
    let raw_lines: Vec<&str> = content.lines().collect();
    let mut parsed_lines = Vec::with_capacity(raw_lines.len());
    let mut toolpath = Vec::new();

    let mut current_x = 0.0f64;
    let mut current_y = 0.0f64;
    let mut current_z = 0.0f64;
    let mut is_rapid = false;
    let mut is_absolute = true;

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;

    toolpath.push(ToolpathPoint {
        x: current_x,
        y: current_y,
        z: current_z,
        line_index: 0,
        is_rapid: true,
    });
    update_bounds(&mut min_x, &mut max_x, current_x);
    update_bounds(&mut min_y, &mut max_y, current_y);
    update_bounds(&mut min_z, &mut max_z, current_z);

    for (i, raw_line) in raw_lines.iter().enumerate() {
        let line = parse_single_line(i, raw_line.to_string());

        if !line.is_comment && !line.is_empty {
            if let Some(ref cmd) = line.command {
                match cmd.as_str() {
                    "G0" | "G00" => is_rapid = true,
                    "G1" | "G01" | "G2" | "G02" | "G3" | "G03" => is_rapid = false,
                    "G90" | "G90.1" => is_absolute = true,
                    "G91" | "G91.1" => is_absolute = false,
                    _ => {}
                }
            }

            let mut has_move = false;
            for (key, value) in &line.params {
                match key {
                    'X' => {
                        let new_val = if is_absolute { *value } else { current_x + *value };
                        current_x = new_val;
                        has_move = true;
                    }
                    'Y' => {
                        let new_val = if is_absolute { *value } else { current_y + *value };
                        current_y = new_val;
                        has_move = true;
                    }
                    'Z' => {
                        let new_val = if is_absolute { *value } else { current_z + *value };
                        current_z = new_val;
                        has_move = true;
                    }
                    _ => {}
                }
            }

            if has_move {
                toolpath.push(ToolpathPoint {
                    x: current_x,
                    y: current_y,
                    z: current_z,
                    line_index: i,
                    is_rapid,
                });
                update_bounds(&mut min_x, &mut max_x, current_x);
                update_bounds(&mut min_y, &mut max_y, current_y);
                update_bounds(&mut min_z, &mut max_z, current_z);
            }
        }

        parsed_lines.push(line);
    }

    if min_x == f64::INFINITY {
        min_x = 0.0;
        max_x = 0.0;
        min_y = 0.0;
        max_y = 0.0;
        min_z = 0.0;
        max_z = 0.0;
    }

    let width = max_x - min_x;
    let height = max_y - min_y;

    Ok(ParseResult {
        lines: parsed_lines,
        toolpath,
        bounds: ToolpathBounds {
            min_x,
            max_x,
            min_y,
            max_y,
            min_z,
            max_z,
            width,
            height,
        },
        total_lines: raw_lines.len(),
    })
}

fn parse_single_line(index: usize, raw: String) -> GCodeLine {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return GCodeLine {
            index,
            raw,
            cleaned: String::new(),
            command: None,
            params: Vec::new(),
            is_comment: false,
            is_empty: true,
        };
    }

    if trimmed.starts_with('%')
        || trimmed.starts_with(';')
        || trimmed.starts_with('(')
        || trimmed.starts_with('/')
    {
        let cleaned_str = trimmed.to_string();
        return GCodeLine {
            index,
            raw,
            cleaned: cleaned_str,
            command: None,
            params: Vec::new(),
            is_comment: true,
            is_empty: false,
        };
    }

    let mut working: String = String::new();
    let mut in_paren_comment = false;
    let mut in_semicolon_comment = false;

    for c in trimmed.chars() {
        if in_paren_comment {
            if c == ')' {
                in_paren_comment = false;
            }
            continue;
        }
        if in_semicolon_comment {
            break;
        }
        match c {
            '(' => in_paren_comment = true,
            ';' => in_semicolon_comment = true,
            '\t' | ' ' => {}
            _ => working.push(c.to_ascii_uppercase()),
        }
    }

    if working.is_empty() {
        return GCodeLine {
            index,
            raw,
            cleaned: String::new(),
            command: None,
            params: Vec::new(),
            is_comment: false,
            is_empty: true,
        };
    }

    let mut command: Option<String> = None;
    let mut params: Vec<(char, f64)> = Vec::new();
    let tokens = regex_tokenize(&working);

    for token in tokens {
        if token.len() < 2 {
            continue;
        }
        let letter = token.chars().next().unwrap();
        let num_str: String = token.chars().skip(1).collect();

        if let Ok(num) = num_str.parse::<f64>() {
            if letter == 'G' && command.is_none() {
                command = Some(format!("G{}", format_num(num)));
            } else if letter == 'M' && command.is_none() {
                command = Some(format!("M{}", format_num(num)));
            } else if ['X', 'Y', 'Z', 'I', 'J', 'K', 'F', 'S', 'T', 'R', 'P', 'Q', 'A', 'B', 'C'].contains(&letter) {
                params.push((letter, num));
            }
        }
    }

    GCodeLine {
        index,
        raw,
        cleaned: working,
        command,
        params,
        is_comment: false,
        is_empty: false,
    }
}

fn regex_tokenize(s: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            let mut token = String::from(c);
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '-' || chars[i] == '+') {
                token.push(chars[i]);
                i += 1;
            }
            tokens.push(token);
        } else if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            let mut token = String::from(c);
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                token.push(chars[i]);
                i += 1;
            }
            tokens.push(token);
        } else {
            i += 1;
        }
    }

    tokens
}

fn format_num(n: f64) -> String {
    if n == n.floor() {
        format!("{:.0}", n)
    } else {
        n.to_string()
    }
}

fn update_bounds(min: &mut f64, max: &mut f64, val: f64) {
    if val < *min {
        *min = val;
    }
    if val > *max {
        *max = val;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FiveAxisConvertResult {
    pub inverse_result: InverseResult,
    pub five_axis_lines: Vec<GCodeLine>,
    pub preview_lines: Vec<FiveAxisPreviewLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FiveAxisPreviewLine {
    pub line_index: usize,
    pub original: String,
    pub converted: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub a: f64,
    pub c: f64,
    pub has_move: bool,
    pub is_comment: bool,
}

fn fmt_f64(v: f64) -> String {
    if (v - v.round()).abs() < 1e-10 {
        format!("{:.0}", v)
    } else {
        let s = format!("{:.6}", v);
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "-" { "0".to_string() } else { trimmed.to_string() }
    }
}

pub fn generate_tool_points(
    lines: &[GCodeLine],
    default_normal_i: f64,
    default_normal_j: f64,
    default_normal_k: f64,
) -> Vec<(usize, ToolPoint, bool)> {
    let mut result: Vec<(usize, ToolPoint, bool)> = Vec::new();

    let mut cx = 0.0f64;
    let mut cy = 0.0f64;
    let mut cz = 0.0f64;
    let mut ci = default_normal_i;
    let mut cj = default_normal_j;
    let mut ck = default_normal_k;
    let mut is_abs = true;
    let mut has_positive_z_move = false;
    let mut prev_z = 0.0f64;

    for line in lines {
        if line.is_comment || line.is_empty {
            continue;
        }

        let mut cmd_move = false;
        if let Some(ref cmd) = line.command {
            if cmd == "G0" || cmd == "G00" || cmd == "G1" || cmd == "G01"
                || cmd == "G2" || cmd == "G02" || cmd == "G3" || cmd == "G03" {
                cmd_move = true;
            }
            if cmd == "G90" || cmd == "G90.1" { is_abs = true; }
            if cmd == "G91" || cmd == "G91.1" { is_abs = false; }
        }

        let mut has_x = false;
        let mut has_y = false;
        let mut has_z = false;
        let mut has_i = false;
        let mut has_j = false;
        let mut has_k = false;
        let mut tx = cx;
        let mut ty = cy;
        let mut tz = cz;
        let mut ti = ci;
        let mut tj = cj;
        let mut tk = ck;

        for (key, val) in &line.params {
            match key {
                'X' => {
                    tx = if is_abs { *val } else { cx + *val };
                    has_x = true;
                }
                'Y' => {
                    ty = if is_abs { *val } else { cy + *val };
                    has_y = true;
                }
                'Z' => {
                    tz = if is_abs { *val } else { cz + *val };
                    has_z = true;
                }
                'I' => { ti = *val; has_i = true; }
                'J' => { tj = *val; has_j = true; }
                'K' => { tk = *val; has_k = true; }
                _ => {}
            }
        }

        if has_z {
            if tz > prev_z + 1e-6 {
                has_positive_z_move = true;
            } else {
                has_positive_z_move = false;
            }
            prev_z = tz;
        }

        let is_retract = has_positive_z_move && !has_x && !has_y && has_z;

        if has_x || has_y || has_z || has_i || has_j || has_k {
            cx = tx; cy = ty; cz = tz; ci = ti; cj = tj; ck = tk;
        }

        if cmd_move && (has_x || has_y || has_z) {
            let (ni, nj, nk) = if is_retract {
                (0.0, 0.0, 1.0)
            } else if has_i || has_j || has_k {
                (ci, cj, ck)
            } else {
                (default_normal_i, default_normal_j, default_normal_k)
            };
            result.push((
                line.index,
                ToolPoint { x: cx, y: cy, z: cz, i: ni, j: nj, k: nk },
                is_retract,
            ));
        }
    }

    result
}

pub fn convert_to_five_axis(
    original_lines: Vec<GCodeLine>,
    cfg: &MachineConfig,
) -> FiveAxisConvertResult {
    let indexed_tps = generate_tool_points(&original_lines, 0.0, 0.0, 1.0);
    let tool_points: Vec<ToolPoint> = indexed_tps.iter().map(|(_, tp, _)| tp.clone()).collect();
    let inv_result = solve_trajectory(tool_points, cfg);

    let mut fap_map: std::collections::HashMap<usize, FiveAxisPoint> = std::collections::HashMap::new();
    for ((idx, _, _), fap) in indexed_tps.iter().zip(inv_result.points.iter()) {
        fap_map.insert(*idx, fap.clone());
    }

    let mut five_axis_lines: Vec<GCodeLine> = Vec::with_capacity(original_lines.len());
    let mut preview_lines: Vec<FiveAxisPreviewLine> = Vec::with_capacity(original_lines.len());

    let mut prev_a: Option<f64> = None;
    let mut prev_c: Option<f64> = None;

    for line in &original_lines {
        let mut converted_parts: Vec<String> = Vec::new();
        let mut has_move = false;
        let mut cur_x: Option<f64> = None;
        let mut cur_y: Option<f64> = None;
        let mut cur_z: Option<f64> = None;
        let mut cur_a: Option<f64> = None;
        let mut cur_c: Option<f64> = None;

        if line.is_comment || line.is_empty {
            five_axis_lines.push(line.clone());
            preview_lines.push(FiveAxisPreviewLine {
                line_index: line.index,
                original: line.raw.clone(),
                converted: line.raw.clone(),
                x: 0.0, y: 0.0, z: 0.0, a: 0.0, c: 0.0,
                has_move: false,
                is_comment: true,
            });
            continue;
        }

        if let Some(ref cmd) = line.command {
            converted_parts.push(cmd.clone());
            if cmd.starts_with("G0") || cmd.starts_with("G1")
                || cmd.starts_with("G2") || cmd.starts_with("G3") {
                has_move = true;
            }
        }

        let fap = fap_map.get(&line.index);

        if let Some(fap) = fap {
            cur_x = Some(fap.x);
            cur_y = Some(fap.y);
            cur_z = Some(fap.z);
            cur_a = Some(fap.a);
            cur_c = Some(fap.c);

            let a_changed = match prev_a {
                Some(pa) => (fap.a - pa).abs() > 0.001,
                None => (fap.a - cfg.a_axis_home).abs() > 0.001,
            };
            let c_changed = match prev_c {
                Some(pc) => (fap.c - pc).abs() > 0.001,
                None => (fap.c - cfg.c_axis_home).abs() > 0.001,
            };

            converted_parts.push(format!("X{}", fmt_f64(fap.x)));
            converted_parts.push(format!("Y{}", fmt_f64(fap.y)));
            converted_parts.push(format!("Z{}", fmt_f64(fap.z)));
            if a_changed || has_move {
                converted_parts.push(format!("A{}", fmt_f64(fap.a)));
            }
            if c_changed || has_move {
                converted_parts.push(format!("C{}", fmt_f64(fap.c)));
            }

            prev_a = Some(fap.a);
            prev_c = Some(fap.c);
        } else {
            for (key, val) in &line.params {
                match key {
                    'X' => { converted_parts.push(format!("X{}", fmt_f64(*val))); cur_x = Some(*val); }
                    'Y' => { converted_parts.push(format!("Y{}", fmt_f64(*val))); cur_y = Some(*val); }
                    'Z' => { converted_parts.push(format!("Z{}", fmt_f64(*val))); cur_z = Some(*val); }
                    'A' => { converted_parts.push(format!("A{}", fmt_f64(*val))); cur_a = Some(*val); prev_a = Some(*val); }
                    'B' => {}
                    'C' => { converted_parts.push(format!("C{}", fmt_f64(*val))); cur_c = Some(*val); prev_c = Some(*val); }
                    'I' | 'J' | 'K' => {}
                    _ => { converted_parts.push(format!("{}{}", key, fmt_f64(*val))); }
                }
            }
        }

        let converted_str = converted_parts.join(" ");
        let cleaned = converted_str.clone();

        let params: Vec<(char, f64)> = {
            let mut p = Vec::new();
            if let Some(v) = cur_x { p.push(('X', v)); }
            if let Some(v) = cur_y { p.push(('Y', v)); }
            if let Some(v) = cur_z { p.push(('Z', v)); }
            if let Some(v) = cur_a { p.push(('A', v)); }
            if let Some(v) = cur_c { p.push(('C', v)); }
            for (key, val) in &line.params {
                if !['X','Y','Z','A','C','I','J','K'].contains(key) {
                    p.push((*key, *val));
                }
            }
            p
        };

        five_axis_lines.push(GCodeLine {
            index: line.index,
            raw: converted_str.clone(),
            cleaned,
            command: line.command.clone(),
            params,
            is_comment: line.is_comment,
            is_empty: line.is_empty,
        });

        preview_lines.push(FiveAxisPreviewLine {
            line_index: line.index,
            original: line.raw.clone(),
            converted: converted_str,
            x: cur_x.unwrap_or(0.0),
            y: cur_y.unwrap_or(0.0),
            z: cur_z.unwrap_or(0.0),
            a: cur_a.unwrap_or(prev_a.unwrap_or(0.0)),
            c: cur_c.unwrap_or(prev_c.unwrap_or(0.0)),
            has_move,
            is_comment: false,
        });
    }

    FiveAxisConvertResult {
        inverse_result: inv_result,
        five_axis_lines,
        preview_lines,
    }
}

#[command]
pub fn get_machine_config(state: tauri::State<'_, crate::state::AppState>) -> Result<MachineConfig, String> {
    Ok(state.machine_config.lock().unwrap().clone())
}

#[command]
pub fn set_machine_config(
    config: MachineConfig,
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<(), String> {
    *state.machine_config.lock().unwrap() = config;
    Ok(())
}

#[command]
pub fn convert_3axis_to_5axis(
    lines: Vec<GCodeLine>,
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<FiveAxisConvertResult, String> {
    let cfg = state.machine_config.lock().unwrap().clone();
    Ok(convert_to_five_axis(lines, &cfg))
}

#[command]
pub fn export_five_axis_gcode(
    lines: Vec<GCodeLine>,
    output_path: String,
    header_comments: Option<Vec<String>>,
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<String, String> {
    let cfg = state.machine_config.lock().unwrap().clone();
    let result = convert_to_five_axis(lines, &cfg);

    let mut output = String::new();

    output.push_str("; ============================================\n");
    output.push_str(";  5-AXIS G-CODE 自动生成\n");
    output.push_str(&format!(";  生成时间: {}\n", chrono_now_str()));
    output.push_str(";  机床结构: A/C 双旋转工作台\n");
    output.push_str(&format!(";  A轴中心: ({}, {}, {}) mm\n",
        fmt_f64(cfg.a_axis_center_x), fmt_f64(cfg.a_axis_center_y), fmt_f64(cfg.a_axis_center_z)));
    output.push_str(&format!(";  C轴中心: ({}, {}, {}) mm\n",
        fmt_f64(cfg.c_axis_center_x), fmt_f64(cfg.c_axis_center_y), fmt_f64(cfg.c_axis_center_z)));
    output.push_str(&format!(";  刀具长度: {} mm\n", fmt_f64(cfg.tool_length)));
    output.push_str(&format!(";  RTCP: {}\n", if cfg.enable_rtcp { "启用" } else { "禁用" }));
    output.push_str(&format!(";  刀路点数: {}\n", result.inverse_result.total_points));
    output.push_str(&format!(";  A轴范围: [{}, {}] °\n",
        fmt_f64(result.inverse_result.min_a), fmt_f64(result.inverse_result.max_a)));
    output.push_str(&format!(";  C轴范围: [{}, {}] °\n",
        fmt_f64(result.inverse_result.min_c), fmt_f64(result.inverse_result.max_c)));
    if result.inverse_result.out_of_range_count > 0 {
        output.push_str(&format!(";  警告: {} 点超出旋转轴行程已裁剪\n", result.inverse_result.out_of_range_count));
    }
    output.push_str("; ============================================\n\n");

    if let Some(comments) = header_comments {
        for c in comments {
            output.push_str(&format!("; {}\n", c));
        }
        output.push('\n');
    }

    output.push_str("G90 G94 G17 G40 G49 G80\n");
    output.push_str(&format!("G0 A{} C{}\n", fmt_f64(cfg.a_axis_home), fmt_f64(cfg.c_axis_home)));
    if cfg.enable_rtcp {
        output.push_str("G43.4 H1 ;启用RTCP刀具中心点控制\n");
    }
    output.push_str("M03 S10000\n\n");

    for line in &result.five_axis_lines {
        output.push_str(&line.raw);
        output.push('\n');
    }

    output.push_str("\nM05\n");
    output.push_str("G49 ;取消刀具长度补偿\n");
    output.push_str(&format!("G0 A{} C{}\n", fmt_f64(cfg.a_axis_home), fmt_f64(cfg.c_axis_home)));
    output.push_str("G91 G28 Z0\n");
    output.push_str("G90\n");
    output.push_str("M30\n");

    std::fs::write(&output_path, output.as_bytes())
        .map_err(|e| format!("写入文件失败: {}", e))?;

    Ok(output_path)
}

fn chrono_now_str() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02} UTC", h, m, s)
}
