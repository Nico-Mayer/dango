//! The `GridData` global: tiles and headings with their places worked out
//! here, from the window's fixed width.

use std::rc::Rc;

use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};

use super::height::{GRID_GAP, GRID_PADDING, HEADING, TILE_TITLE, WIDTH};
use super::icon;
use crate::protocol::{GridItem, TileContent};
use crate::slint_shell::generated::{GridData, LauncherWindow, TileData, TileKind};
use crate::slint_shell::icons::Icons;
use crate::ui::snapshot::GridBody;

pub struct Writer {
    tiles: Rc<VecModel<TileData>>,
    selected: Option<String>,
}

impl Writer {
    pub fn new(ui: &LauncherWindow) -> Self {
        let tiles = Rc::new(VecModel::default());
        ui.global::<GridData>()
            .set_tiles(ModelRc::from(tiles.clone()));
        Self {
            tiles,
            selected: None,
        }
    }

    pub fn clear(&mut self) {
        self.tiles.set_vec(Vec::new());
        self.selected = None;
    }

    pub fn write(&mut self, ui: &LauncherWindow, grid: &GridBody, icons: &Icons) {
        let Layout {
            columns,
            inner,
            width,
            box_height,
            row_height,
        } = Layout::of(grid);

        let mut tiles = Vec::new();
        let mut top = GRID_GAP;
        for section in &grid.sections {
            if let Some(title) = &section.title {
                tiles.push(TileData {
                    heading: title.as_str().into(),
                    heading_subtitle: section.subtitle.clone().unwrap_or_default().into(),
                    x: GRID_PADDING,
                    y: top,
                    width: inner,
                    height: HEADING,
                    ..Default::default()
                });
                top += HEADING;
            }
            for (index, item) in section.items.iter().enumerate() {
                let (row, column) = (index / columns, index % columns);
                tiles.push(TileData {
                    x: GRID_PADDING + column as f32 * (width + GRID_GAP),
                    y: top + row as f32 * row_height,
                    width,
                    height: box_height + TILE_TITLE,
                    box_height,
                    selected: grid.selected.as_deref() == Some(item.id.as_str()),
                    ..tile(item, icons)
                });
            }
            top += section.items.len().div_ceil(columns) as f32 * row_height;
        }
        ui.global::<GridData>().set_content_height(top + GRID_GAP);
        self.tiles.set_vec(tiles);

        if grid.selected != self.selected {
            let place = self
                .tiles
                .iter()
                .find(|tile| Some(tile.id.as_str()) == grid.selected.as_deref())
                .map(|tile| (tile.y, tile.height));
            if let Some((top, height)) = place {
                ui.invoke_reveal_tile(top, height);
            }
            self.selected = grid.selected.clone();
        }
    }
}

struct Layout {
    columns: usize,
    inner: f32,
    width: f32,
    box_height: f32,
    row_height: f32,
}

impl Layout {
    fn of(grid: &GridBody) -> Self {
        let columns = usize::from(grid.columns.max(1));
        let inner = WIDTH - 2.0 * GRID_PADDING;
        let width = (inner - GRID_GAP * (columns as f32 - 1.0)) / columns as f32;
        let box_height = width / grid.aspect.max(0.1);
        Self {
            columns,
            inner,
            width,
            box_height,
            row_height: box_height + TILE_TITLE + GRID_GAP,
        }
    }
}

/// How tall the tiles and headings are together, as `write` places them.
pub fn content_height(grid: &GridBody) -> f32 {
    let layout = Layout::of(grid);
    let sections = grid.sections.iter().map(|section| {
        let heading = if section.title.is_some() {
            HEADING
        } else {
            0.0
        };
        heading + section.items.len().div_ceil(layout.columns) as f32 * layout.row_height
    });
    2.0 * GRID_GAP + sections.sum::<f32>()
}

fn tile(item: &GridItem, icons: &Icons) -> TileData {
    let base = TileData {
        id: item.id.as_str().into(),
        title: item.title.as_str().into(),
        ..Default::default()
    };
    match &item.content {
        TileContent::Image { image } => {
            let (image, image_kind) = icon(icons, Some(image));
            TileData {
                kind: TileKind::Image,
                image,
                image_kind,
                ..base
            }
        }
        TileContent::Color { color } => TileData {
            kind: TileKind::Color,
            color: parse_color(color).unwrap_or_default(),
            ..base
        },
        TileContent::Glyph { glyph } => TileData {
            kind: TileKind::Glyph,
            glyph: glyph.as_str().into(),
            ..base
        },
        TileContent::Empty => base,
    }
}

/// `#rrggbb`, the only colour form the protocol takes.
fn parse_color(text: &str) -> Option<Color> {
    let color = crate::config::themes::parse_rgb(text)?;
    Some(Color::from_rgb_u8(color.r, color.g, color.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_takes_only_six_hex_digits() {
        assert_eq!(parse_color("#ff0000"), Some(Color::from_rgb_u8(0xff, 0, 0)));
        for bad in ["#ff000080", "#f00", "#+12345"] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
    }
}
