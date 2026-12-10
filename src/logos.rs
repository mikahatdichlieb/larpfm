use ratatui::prelude::*;

pub const NAMES: &[&str] = &["Pixel", "Compact", "Gothic", "Smoke", "Drip"];

const FONT: [[&str; 5]; 6] = [
    ["#....", "#....", "#....", "#....", "#####"], // L
    [".###.", "#...#", "#####", "#...#", "#...#"], // A
    ["####.", "#...#", "####.", "#..#.", "#...#"], // R
    ["####.", "#...#", "####.", "#....", "#...."], // P
    ["#####", "#....", "####.", "#....", "#...."], // F
    ["#...#", "##.##", "#.#.#", "#...#", "#...#"], // M
];

const COMPACT: &[&str] = &[
    "▜       ▄▖▖  ▖",
    "▐ ▀▌▛▘▛▌▙▖▛▖▞▌",
    "▐▖█▌▌ ▙▌▌ ▌▝ ▌",
    "      ▌       ",
];

const GOTHIC: &[&str] = &[
    " ██▓    ▄▄▄       ██▀███   ██▓███    █████▒███▄ ▄███▓",
    "▓██▒   ▒████▄    ▓██ ▒ ██▒▓██░  ██▒▓██   ▒▓██▒▀█▀ ██▒",
    "▒██░   ▒██  ▀█▄  ▓██ ░▄█ ▒▓██░ ██▓▒▒████ ░▓██    ▓██░",
    "▒██░   ░██▄▄▄▄██ ▒██▀▀█▄  ▒██▄█▓▒ ▒░▓█▒  ░▒██    ▒██ ",
    "░██████▒▓█   ▓██▒░██▓ ▒██▒▒██▒ ░  ░░▒█░   ▒██▒   ░██▒",
    "░ ▒░▓  ░▒▒   ▓▒█░░ ▒▓ ░▒▓░▒▓▒░ ░  ░ ▒ ░   ░ ▒░   ░  ░",
    "░ ░ ▒  ░ ▒   ▒▒ ░  ░▒ ░ ▒░░▒ ░      ░     ░  ░      ░",
    "  ░ ░    ░   ▒     ░░   ░ ░░        ░ ░   ░      ░   ",
    "    ░  ░     ░  ░   ░                            ░   ",
];

const SMOKE: &[&str] = &[
    r##" ████                                ███████████ ██████   ██████"##,
    r##"░░███                               ░░███░░░░░░█░░██████ ██████ "##,
    r##" ░███   ██████   ████████  ████████  ░███   █ ░  ░███░█████░███ "##,
    r##" ░███  ░░░░░███ ░░███░░███░░███░░███ ░███████    ░███░░███ ░███ "##,
    r##" ░███   ███████  ░███ ░░░  ░███ ░███ ░███░░░█    ░███ ░░░  ░███ "##,
    r##" ░███  ███░░███  ░███      ░███ ░███ ░███  ░     ░███      ░███ "##,
    r##" █████░░████████ █████     ░███████  █████       █████     █████"##,
    r##"░░░░░  ░░░░░░░░ ░░░░░      ░███░░░  ░░░░░       ░░░░░     ░░░░░ "##,
    r##"                           ░███                                 "##,
    r##"                           █████                                "##,
    r##"                          ░░░░░                                 "##,
];

const DRIP: &[&str] = &[
    r##"oooo                                oooooooooooo ooo        ooooo"##,
    r##"`888                                `888'     `8 `88.       .888'"##,
    r##" 888   .oooo.   oooo d8b oo.ooooo.   888          888b     d'888 "##,
    r##" 888  `P  )88b  `888""8P  888' `88b  888oooo8     8 Y88. .P  888 "##,
    r##" 888   .oP"888   888      888   888  888    "     8  `888'   888 "##,
    r##" 888  d8(  888   888      888   888  888          8    Y     888 "##,
    r##"o888o `Y888""8o d888b     888bod8P' o888o        o8o        o888o"##,
    r##"                          888                                    "##,
    r##"                         o888o                                   "##,
];

/// Rows of logo `i`, trailing blank rows dropped and all rows padded to one width
/// (centering is per line, so ragged rows would drift).
pub fn rows(i: usize) -> Vec<String> {
    let mut r: Vec<String> = match i {
        0 => (0..5)
            .map(|y| {
                FONT.iter()
                    .map(|g| g[y].replace('#', "██").replace('.', "  ") + "  ")
                    .collect::<String>()
            })
            .collect(),
        _ => [COMPACT, GOTHIC, SMOKE, DRIP][i - 1]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };
    while r.last().is_some_and(|l| l.trim().is_empty()) {
        r.pop();
    }
    let w = r.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    r.iter_mut()
        .for_each(|l| l.extend(std::iter::repeat_n(' ', w - l.chars().count())));
    r
}

pub fn lines(i: usize, accent: Color) -> Vec<Line<'static>> {
    rows(i)
        .into_iter()
        .map(|l| Line::from(l.fg(accent).bold()))
        .collect()
}
