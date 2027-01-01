use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use undertone_palette::{Palette, Rgb};

pub struct Neovim;

fn colors(p: &Palette) -> String {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let mut out = String::from("{\n");
    for (name, c) in [
        ("bg", p.background),
        ("surface", p.surface),
        ("border", p.border),
        ("text", p.text),
        ("muted", p.muted),
        ("accent", p.accent),
        ("on_accent", p.on_accent),
        ("selection", p.selection),
        ("error", p.error),
        ("warning", p.warning),
        ("success", p.success),
        ("info", p.info),
        ("red", red),
        ("green", green),
        ("yellow", yellow),
        ("blue", blue),
        ("magenta", magenta),
        ("cyan", cyan),
        ("add", p.background.mix(p.success, 0.2)),
        ("change", p.background.mix(p.warning, 0.2)),
        ("delete", p.background.mix(p.error, 0.2)),
    ] {
        out += &format!("    {name} = \"{c}\",\n");
    }
    let ansi: Vec<String> = p.ansi.iter().map(|c: &Rgb| format!("\"{c}\"")).collect();
    out + &format!("    ansi = {{ {} }},\n  }}", ansi.join(", "))
}

fn scheme(choice: &Choice) -> String {
    format!(
        r#"-- Written by Undertone. Changes here are replaced.
local palettes = {{
  light = {},
  dark = {},
}}
vim.cmd("highlight clear")
vim.g.colors_name = "undertone"
vim.o.termguicolors = true
local c = palettes[vim.o.background]
for i, color in ipairs(c.ansi) do
  vim.g["terminal_color_" .. (i - 1)] = color
end
local groups = {{
  Normal = {{ fg = c.text, bg = c.bg }},
  NormalFloat = {{ fg = c.text, bg = c.surface }},
  FloatBorder = {{ fg = c.border, bg = c.surface }},
  Cursor = {{ fg = c.on_accent, bg = c.accent }},
  CursorLine = {{ bg = c.surface }},
  CursorColumn = {{ bg = c.surface }},
  ColorColumn = {{ bg = c.surface }},
  LineNr = {{ fg = c.muted }},
  CursorLineNr = {{ fg = c.accent, bold = true }},
  SignColumn = {{ bg = c.bg }},
  Folded = {{ fg = c.muted, bg = c.surface }},
  Visual = {{ bg = c.selection }},
  Search = {{ fg = c.text, bg = c.selection }},
  IncSearch = {{ fg = c.on_accent, bg = c.accent }},
  CurSearch = {{ link = "IncSearch" }},
  MatchParen = {{ fg = c.accent, bold = true }},
  Pmenu = {{ fg = c.text, bg = c.surface }},
  PmenuSel = {{ fg = c.on_accent, bg = c.accent }},
  PmenuSbar = {{ bg = c.surface }},
  PmenuThumb = {{ bg = c.border }},
  StatusLine = {{ fg = c.text, bg = c.surface }},
  StatusLineNC = {{ fg = c.muted, bg = c.surface }},
  TabLine = {{ fg = c.muted, bg = c.surface }},
  TabLineFill = {{ bg = c.surface }},
  TabLineSel = {{ fg = c.on_accent, bg = c.accent }},
  WinSeparator = {{ fg = c.border }},
  NonText = {{ fg = c.border }},
  Whitespace = {{ fg = c.border }},
  Directory = {{ fg = c.blue }},
  Title = {{ fg = c.accent, bold = true }},
  Question = {{ fg = c.accent }},
  MoreMsg = {{ fg = c.accent }},
  ErrorMsg = {{ fg = c.error }},
  WarningMsg = {{ fg = c.warning }},
  DiffAdd = {{ bg = c.add }},
  DiffChange = {{ bg = c.change }},
  DiffDelete = {{ bg = c.delete }},
  DiffText = {{ bg = c.selection }},
  Added = {{ fg = c.success }},
  Changed = {{ fg = c.warning }},
  Removed = {{ fg = c.error }},
  Comment = {{ fg = c.muted, italic = true }},
  String = {{ fg = c.green }},
  Constant = {{ fg = c.yellow }},
  Number = {{ fg = c.yellow }},
  Identifier = {{ fg = c.text }},
  Function = {{ fg = c.blue }},
  Statement = {{ fg = c.magenta }},
  Keyword = {{ fg = c.magenta }},
  Operator = {{ fg = c.text }},
  Delimiter = {{ fg = c.text }},
  PreProc = {{ fg = c.red }},
  Type = {{ fg = c.cyan }},
  Special = {{ fg = c.red }},
  Underlined = {{ fg = c.accent, underline = true }},
  Error = {{ fg = c.error }},
  Todo = {{ fg = c.on_accent, bg = c.warning }},
  DiagnosticError = {{ fg = c.error }},
  DiagnosticWarn = {{ fg = c.warning }},
  DiagnosticInfo = {{ fg = c.info }},
  DiagnosticHint = {{ fg = c.muted }},
  DiagnosticOk = {{ fg = c.success }},
  ["@variable"] = {{ fg = c.text }},
}}
for name, value in pairs(groups) do
  vim.api.nvim_set_hl(0, name, value)
end
"#,
        colors(&choice.light),
        colors(&choice.dark)
    )
}

impl Adapter for Neovim {
    fn id(&self) -> &'static str {
        "neovim"
    }
    fn name(&self) -> &'static str {
        "Neovim"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.tool("nvim")?;
        Some(Target::Ready("The next time you open it".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = sys.home().join(".config/nvim");
        // Neovim runs this file by itself after the person's own settings, which stay untouched.
        let start = "-- Written by Undertone.\npcall(vim.cmd.colorscheme, \"undertone\")\n";
        Ok(vec![
            (Resource::File { path: folder.join("colors/undertone.lua") }, scheme(choice).into()),
            (Resource::File { path: folder.join("after/plugin/undertone.lua") }, start.into()),
        ])
    }
}
