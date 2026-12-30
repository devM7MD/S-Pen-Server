use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct MappingConfig {
    pub desktop_x: i32,
    pub desktop_y: i32,
    pub desktop_w: i32,
    pub desktop_h: i32,
    #[serde(default = "default_preserve_aspect")]
    pub preserve_aspect: bool,
}

fn default_preserve_aspect() -> bool {
    true
}

#[derive(Debug, Serialize, Clone)]
pub struct MonitorInfo {
    pub id: u16,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for MappingConfig {
    fn default() -> Self {
        Self {
            desktop_x: 0,
            desktop_y: 0,
            desktop_w: 1920,
            desktop_h: 1080,
            preserve_aspect: true,
        }
    }
}

impl MappingConfig {
    pub fn map_normalized(
        &self,
        x: f64,
        y: f64,
        source_aspect: f64,
        preserve_aspect: bool,
    ) -> (i32, i32) {
        let desktop_w = self.desktop_w.max(1) as f64;
        let desktop_h = self.desktop_h.max(1) as f64;
        let nx = x.clamp(0.0, 1.0);
        let ny = y.clamp(0.0, 1.0);
        let (mapped_w, mapped_h) = if preserve_aspect {
            let desktop_aspect = desktop_w / desktop_h;
            if source_aspect > desktop_aspect {
                (desktop_w, desktop_w / source_aspect)
            } else {
                (desktop_h * source_aspect, desktop_h)
            }
        } else {
            (desktop_w, desktop_h)
        };
        let offset_x = (desktop_w - mapped_w) / 2.0;
        let offset_y = (desktop_h - mapped_h) / 2.0;
        let mapped_x = self.desktop_x as f64 + offset_x + nx * mapped_w;
        let mapped_y = self.desktop_y as f64 + offset_y + ny * mapped_h;

        let min_x = self.desktop_x + offset_x.round() as i32;
        let min_y = self.desktop_y + offset_y.round() as i32;
        (
            (mapped_x.round() as i32).clamp(min_x, min_x + mapped_w.round() as i32 - 1),
            (mapped_y.round() as i32).clamp(min_y, min_y + mapped_h.round() as i32 - 1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_full_tablet_to_full_desktop() {
        let mapping = MappingConfig {
            desktop_x: 0,
            desktop_y: 0,
            desktop_w: 1920,
            desktop_h: 1080,
            preserve_aspect: true,
        };
        assert_eq!(
            mapping.map_normalized(0.5, 0.5, 2560.0 / 1440.0, true),
            (960, 540)
        );
    }

    #[test]
    fn maps_to_desktop_region() {
        let mapping = MappingConfig {
            desktop_x: 100,
            desktop_y: 50,
            desktop_w: 800,
            desktop_h: 600,
            preserve_aspect: true,
        };
        assert_eq!(
            mapping.map_normalized(0.0, 0.0, 2560.0 / 1440.0, true),
            (100, 125)
        );
        assert_eq!(
            mapping.map_normalized(1.0, 1.0, 2560.0 / 1440.0, true),
            (899, 574)
        );
    }

    #[test]
    fn preserves_tablet_aspect_ratio_inside_monitor() {
        let monitor = MappingConfig {
            desktop_x: 0,
            desktop_y: 0,
            desktop_w: 1920,
            desktop_h: 1080,
            preserve_aspect: true,
        };

        assert_eq!(monitor.map_normalized(0.0, 0.0, 2.0, true), (0, 60));
        assert_eq!(monitor.map_normalized(1.0, 1.0, 2.0, true), (1919, 1019));
        assert_eq!(monitor.map_normalized(0.5, 0.5, 2.0, true), (960, 540));
    }

    #[test]
    fn stretch_uses_the_entire_monitor_rectangle() {
        let monitor = MappingConfig {
            desktop_x: 100,
            desktop_y: 50,
            desktop_w: 800,
            desktop_h: 600,
            preserve_aspect: false,
        };
        assert_eq!(monitor.map_normalized(0.0, 0.0, 2.0, false), (100, 50));
        assert_eq!(monitor.map_normalized(1.0, 1.0, 2.0, false), (899, 649));
    }
}
