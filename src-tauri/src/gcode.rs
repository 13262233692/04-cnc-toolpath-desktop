use serde::{Deserialize, Serialize};
use std::fs;
use tauri::command;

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
