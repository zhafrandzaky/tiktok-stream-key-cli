#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

impl Orientation {
    pub fn as_str(self) -> &'static str {
        match self {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualitySpec {
    pub key: &'static str,
    pub label: &'static str,
    pub short_side: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

pub const QUALITY_SPECS: &[QualitySpec] = &[
    QualitySpec {
        key: "AUTO",
        label: "Auto",
        short_side: 1080,
        fps: 60,
        bitrate_kbps: 6000,
    },
    QualitySpec {
        key: "ORIGION",
        label: "Original",
        short_side: 1080,
        fps: 60,
        bitrate_kbps: 6000,
    },
    QualitySpec {
        key: "SD1",
        label: "360p",
        short_side: 360,
        fps: 30,
        bitrate_kbps: 1200,
    },
    QualitySpec {
        key: "SD2",
        label: "540p",
        short_side: 540,
        fps: 30,
        bitrate_kbps: 2500,
    },
    QualitySpec {
        key: "HD1",
        label: "720p",
        short_side: 720,
        fps: 30,
        bitrate_kbps: 4000,
    },
    QualitySpec {
        key: "FULL_HD1",
        label: "1080p",
        short_side: 1080,
        fps: 30,
        bitrate_kbps: 6000,
    },
    QualitySpec {
        key: "pm_mt_video_720p60",
        label: "720p60",
        short_side: 720,
        fps: 60,
        bitrate_kbps: 4500,
    },
    QualitySpec {
        key: "pm_mt_video_1080p60",
        label: "1080p60",
        short_side: 1080,
        fps: 60,
        bitrate_kbps: 8000,
    },
    QualitySpec {
        key: "ttlive_videoQuality_option_2k",
        label: "2K",
        short_side: 1440,
        fps: 30,
        bitrate_kbps: 10000,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityOption {
    pub key: String,
    pub label: String,
    pub short_side: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub width: u32,
    pub height: u32,
    pub orientation: Orientation,
    pub available: bool,
}

fn spec_fields(key: &str, response_label: Option<&str>) -> (String, u32, u32, u32) {
    if let Some(spec) = QUALITY_SPECS.iter().find(|spec| spec.key == key) {
        return (
            spec.label.to_string(),
            spec.short_side,
            spec.fps,
            spec.bitrate_kbps,
        );
    }
    (
        response_label.unwrap_or("Custom").to_string(),
        1080,
        30,
        6000,
    )
}

pub fn quality_options(
    resolution_names: &[(String, String)],
    candidate_resolutions: &[String],
    orientation: Orientation,
) -> Vec<QualityOption> {
    let keys: Vec<String> = if resolution_names.is_empty() {
        QUALITY_SPECS
            .iter()
            .map(|spec| spec.key.to_string())
            .collect()
    } else {
        let mut ordered: Vec<String> = QUALITY_SPECS
            .iter()
            .filter(|spec| resolution_names.iter().any(|(key, _)| key == spec.key))
            .map(|spec| spec.key.to_string())
            .collect();
        for (key, _) in resolution_names {
            if !ordered.contains(key) {
                ordered.push(key.clone());
            }
        }
        ordered
    };

    keys.into_iter()
        .map(|key| {
            let response_label = resolution_names
                .iter()
                .find(|(name, _)| name == &key)
                .map(|(_, label)| label.as_str());
            let (label, short_side, fps, bitrate_kbps) = spec_fields(&key, response_label);
            let long_side = ((short_side as f64 * 16.0) / 9.0).round() as u32;
            let (width, height) = match orientation {
                Orientation::Portrait => (short_side, long_side),
                Orientation::Landscape => (long_side, short_side),
            };
            let available = candidate_resolutions.is_empty()
                || key == "AUTO"
                || key == "ORIGION"
                || candidate_resolutions
                    .iter()
                    .any(|candidate| candidate == &key);
            QualityOption {
                key,
                label,
                short_side,
                fps,
                bitrate_kbps,
                width,
                height,
                orientation,
                available,
            }
        })
        .collect()
}

pub fn default_quality_index(options: &[QualityOption]) -> usize {
    options
        .iter()
        .position(|option| option.key == "AUTO")
        .unwrap_or(0)
}

pub fn guidance_text(option: &QualityOption) -> String {
    format!(
        "{} × {} ({}) · {} fps · {} kbps CBR · keyframe 1s",
        option.width,
        option.height,
        option.orientation.as_str(),
        option.fps,
        option.bitrate_kbps
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_known_specs_and_marks_candidate_availability() {
        let names = vec![
            ("HD1".to_string(), "720p".to_string()),
            ("AUTO".to_string(), "Auto".to_string()),
            ("WEIRD".to_string(), "Weird".to_string()),
        ];
        let candidates = vec![
            "SD1".to_string(),
            "SD2".to_string(),
            "HD1".to_string(),
            "FULL_HD1".to_string(),
        ];
        let options = quality_options(&names, &candidates, Orientation::Portrait);
        let keys: Vec<&str> = options.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, vec!["AUTO", "HD1", "WEIRD"]);
        assert!(options[0].available);
        assert!(options[1].available);
        assert!(!options[2].available);
        assert_eq!(options[2].label, "Weird");
        assert_eq!(options[2].short_side, 1080);
        assert_eq!(options[2].fps, 30);
        assert_eq!(options[2].bitrate_kbps, 6000);
    }

    #[test]
    fn empty_names_include_full_table_and_auto_always_available() {
        let options = quality_options(
            &[],
            &["SD1".to_string(), "HD1".to_string()],
            Orientation::Landscape,
        );
        assert_eq!(options.len(), QUALITY_SPECS.len());
        let auto = options.iter().find(|o| o.key == "AUTO").unwrap();
        let origion = options.iter().find(|o| o.key == "ORIGION").unwrap();
        let sd2 = options.iter().find(|o| o.key == "SD2").unwrap();
        let hd1 = options.iter().find(|o| o.key == "HD1").unwrap();
        assert!(auto.available);
        assert!(origion.available);
        assert!(!sd2.available);
        assert!(hd1.available);
    }

    #[test]
    fn dimensions_follow_orientation() {
        let candidates = vec!["HD1".to_string()];
        let portrait = &quality_options(
            &[("HD1".into(), "720p".into())],
            &candidates,
            Orientation::Portrait,
        )[0];
        assert_eq!((portrait.width, portrait.height), (720, 1280));
        let landscape = &quality_options(
            &[("HD1".into(), "720p".into())],
            &candidates,
            Orientation::Landscape,
        )[0];
        assert_eq!((landscape.width, landscape.height), (1280, 720));
    }

    #[test]
    fn default_quality_prefers_auto_then_first() {
        let options = quality_options(
            &[
                ("HD1".into(), "720p".into()),
                ("AUTO".into(), "Auto".into()),
            ],
            &[],
            Orientation::Portrait,
        );
        assert_eq!(options[0].key, "AUTO");
        assert_eq!(default_quality_index(&options), 0);
        let mut reordered = options.clone();
        reordered.rotate_left(1);
        assert_eq!(default_quality_index(&reordered), 1);
        let no_auto = quality_options(&[("HD1".into(), "720p".into())], &[], Orientation::Portrait);
        assert_eq!(default_quality_index(&no_auto), 0);
        assert_eq!(default_quality_index(&[]), 0);
    }

    #[test]
    fn guidance_text_is_exact() {
        let options = quality_options(&[("HD1".into(), "720p".into())], &[], Orientation::Portrait);
        assert_eq!(
            guidance_text(&options[0]),
            "720 × 1280 (portrait) · 30 fps · 4000 kbps CBR · keyframe 1s"
        );
    }
}
