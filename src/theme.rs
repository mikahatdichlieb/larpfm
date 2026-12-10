use ratatui::style::Color::{self, Rgb};

pub struct Theme {
    pub name: &'static str,
    pub accent: Color,
    pub panel: Color,
    pub dim: Color,
}

const fn t(name: &'static str, a: (u8, u8, u8), p: (u8, u8, u8), d: (u8, u8, u8)) -> Theme {
    Theme {
        name,
        accent: Rgb(a.0, a.1, a.2),
        panel: Rgb(p.0, p.1, p.2),
        dim: Rgb(d.0, d.1, d.2),
    }
}

pub const DEFAULT: usize = 1;

pub const THEMES: &[Theme] = &[
    // ANSI palette colors: the terminal's own theme decides the actual shades
    Theme {
        name: "System",
        accent: Color::Cyan,
        panel: Color::Reset,
        dim: Color::DarkGray,
    },
    t("Claude", (204, 120, 92), (24, 24, 24), (140, 140, 140)),
    t("Catppuccin", (203, 166, 247), (24, 24, 37), (127, 132, 156)),
    t("Dracula", (189, 147, 249), (33, 34, 44), (98, 114, 164)),
    t("Nord", (136, 192, 208), (46, 52, 64), (122, 133, 153)),
    t("Gruvbox", (254, 128, 25), (40, 40, 40), (146, 131, 116)),
    t("Tokyo Night", (122, 162, 247), (26, 27, 38), (86, 95, 137)),
    t("Solarized", (38, 139, 210), (0, 43, 54), (101, 123, 131)),
    t("Rosé Pine", (235, 188, 186), (25, 23, 36), (110, 106, 134)),
    t("Everforest", (167, 192, 128), (45, 53, 59), (133, 146, 137)),
    t("Monokai", (166, 226, 46), (39, 40, 34), (117, 113, 94)),
];
